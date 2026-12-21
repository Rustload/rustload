//! Runs a plugin in QuickJS. Every run gets its own thread and its own engine, gone when it ends:
//! nothing stays in memory between runs, and a plugin cannot hold up the rest of Rustload. The only
//! way out of the engine is `ctx` (see runtime.js): no files, no processes, no environment.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    future::{Future, poll_fn},
    pin::pin,
    rc::Rc,
    sync::Arc,
    task::Poll,
    time::{Duration, Instant},
};

use rquickjs::{
    AsyncContext, AsyncRuntime, CaughtError, Ctx, Function, Module, Object, Promise, Value as JsValue, function::Async,
};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;

use super::network::Network;
use crate::util::escape_control;

/// Memory of the JavaScript engine.
const MEMORY_LIMIT: usize = 32 * 1024 * 1024;
const JS_STACK: usize = 512 * 1024;
/// Of the thread; the engine only checks its own limit, above what Rust uses.
const THREAD_STACK: usize = 4 * 1024 * 1024;
/// Time the plugin may spend computing, waiting (network, `sleep`) not included.
const CPU_LIMIT: Duration = Duration::from_millis(if cfg!(test) { 1000 } else { 5000 });
/// Time given to a run to stop by itself before it is abandoned.
const GRACE: Duration = Duration::from_secs(3);
/// Lines a run can write to the logs, and their length.
const LOG_LINES: u32 = 100;
const LOG_LINE_LEN: usize = 500;

const OUT_OF_MEMORY: &str = "the plugin ran out of memory";

const BOOTSTRAP: &str = include_str!("runtime.js");

/// A plugin file to run.
#[derive(Clone)]
pub struct Script {
    pub id: String,
    pub source: Arc<str>,
}

/// What a hook receives.
pub struct Call {
    pub hook: &'static str,
    /// Arguments before `ctx`.
    pub args: Vec<Value>,
    pub settings: Value,
    pub packages: Value,
    pub network: Network,
}

/// Evaluates the plugin and returns its description, see `describe` in runtime.js.
pub async fn describe(script: Script, limit: Duration, stop: CancellationToken) -> Result<Value, String> {
    run(script, None, limit, stop).await
}

/// Calls a hook and returns its result.
pub async fn call(script: Script, call: Call, limit: Duration, stop: CancellationToken) -> Result<Value, String> {
    run(script, Some(call), limit, stop).await
}

async fn run(script: Script, call: Option<Call>, limit: Duration, stop: CancellationToken) -> Result<Value, String> {
    let too_long = move || format!("the plugin took more than {} seconds", limit.as_secs());
    let (mut tx, rx) = tokio::sync::oneshot::channel();
    let tokio = tokio::runtime::Handle::current();
    // Not a thread of Tokio's pool, which waits for all of them when Rustload stops: a run that
    // escaped the limits would keep it from exiting.
    std::thread::Builder::new()
        .name("plugin".into())
        .stack_size(THREAD_STACK)
        .spawn(move || {
            let result = tokio.block_on(async {
                tokio::select! {
                    // Nobody waits for the result anymore.
                    _ = tx.closed() => Err(String::new()),
                    _ = stop.cancelled() => Err("Rustload is stopping".into()),
                    result = tokio::time::timeout(limit, execute(&script, call)) => {
                        result.unwrap_or_else(|_| Err(too_long()))
                    }
                }
            });
            let _ = tx.send(result);
        })
        .map_err(|error| format!("cannot start the plugin: {error}"))?;
    match tokio::time::timeout(limit + GRACE, rx).await {
        Ok(Ok(result)) => result,
        Ok(Err(_)) => Err("the plugin crashed".into()),
        Err(_) => Err(too_long()),
    }
}

async fn execute(script: &Script, call: Option<Call>) -> Result<Value, String> {
    let engine_error = |error: rquickjs::Error| format!("cannot start the plugin: {error}");
    let runtime = AsyncRuntime::new().map_err(engine_error)?;
    runtime.set_memory_limit(MEMORY_LIMIT).await;
    runtime.set_max_stack_size(JS_STACK).await;
    let meter = Rc::new(Meter::default());
    let watched = meter.clone();
    runtime.set_interrupt_handler(Some(Box::new(move || watched.exceeded()))).await;
    let context = AsyncContext::full(&runtime).await.map_err(engine_error)?;

    let run = context.async_with(async |ctx| {
        let result = evaluate(&ctx, script, call).await;
        result.map_err(|error| explain(&ctx, &script.id, error))
    });
    let result = meter.watch(run).await.ok_or("the plugin used too much processor time")?;
    // A job of the engine only fails when it lacks memory: the errors of the plugin reject promises.
    let text = result.map_err(|_| OUT_OF_MEMORY)??;
    serde_json::from_str(&text).map_err(|error| error.to_string())
}

async fn evaluate<'js>(ctx: &Ctx<'js>, script: &Script, call: Option<Call>) -> rquickjs::Result<String> {
    let bootstrap: Object = ctx.eval(BOOTSTRAP)?;
    let (module, loaded) = Module::declare(ctx.clone(), format!("{}.js", script.id), &*script.source)?.eval()?;
    loaded.into_future::<()>().await?;
    let plugin: JsValue = module.namespace()?.get("default")?;
    let Some(call) = call else {
        return bootstrap.get::<_, Function>("describe")?.call((plugin,));
    };

    let native = Object::new(ctx.clone())?;
    let id = script.id.clone();
    let network = Rc::new(call.network);
    let secrets = network.clone();
    let lines = Cell::new(0);
    native.set(
        "log",
        Function::new(ctx.clone(), move |text: String| {
            lines.set(lines.get() + 1);
            if lines.get() <= LOG_LINES {
                let text: String = secrets.mask(&text).chars().take(LOG_LINE_LEN).collect();
                tracing::info!("plugin {id}: {}", escape_control(&text));
            }
        })?,
    )?;
    let sleep = Async(|ms: f64| tokio::time::sleep(Duration::from_millis(ms.max(0.0) as u64)));
    native.set("sleep", Function::new(ctx.clone(), sleep)?)?;
    let fetch = Async(move |request: String| {
        let network = network.clone();
        async move { fetch(&network, &request).await }
    });
    native.set("fetch", Function::new(ctx.clone(), fetch)?)?;

    let input = json!({ "args": call.args, "settings": call.settings, "packages": call.packages });
    let result: Promise = bootstrap.get::<_, Function>("call")?.call((plugin, call.hook, input.to_string(), native))?;
    result.into_future().await
}

#[derive(Deserialize)]
struct Request {
    url: String,
    method: String,
    headers: HashMap<String, String>,
    body: Option<String>,
}

/// `[head, body]`, where the head is `{ status, url, headers }` or `{ error }`.
async fn fetch(network: &Network, request: &str) -> Vec<String> {
    let answer = match serde_json::from_str::<Request>(request) {
        Ok(request) => network.fetch(&request.url, &request.method, &request.headers, request.body).await,
        Err(error) => Err(format!("invalid request: {error}")),
    };
    match answer {
        Ok(answer) => {
            let head = json!({ "status": answer.status, "url": answer.url, "headers": answer.headers });
            vec![head.to_string(), answer.body]
        }
        Err(error) => vec![json!({ "error": error }).to_string(), String::new()],
    }
}

/// The error of a plugin in one line, with the line of its file unless the author wrote the message
/// (`throw new Error('…')`).
fn explain(ctx: &Ctx<'_>, id: &str, error: rquickjs::Error) -> String {
    let exception = match CaughtError::from_error(ctx, error) {
        CaughtError::Exception(exception) => exception,
        // Without the memory to make an error.
        CaughtError::Value(value) if value.is_null() => return OUT_OF_MEMORY.into(),
        CaughtError::Value(value) => {
            return value.as_string().and_then(|text| text.to_string().ok()).unwrap_or("the plugin failed".into());
        }
        CaughtError::Error(error) => return error.to_string(),
    };
    let message = exception.message().unwrap_or_default();
    let name = exception.as_object().get::<_, String>("name").unwrap_or_default();
    if name == "Error" && !message.is_empty() {
        return message;
    }
    let stack = exception.stack().unwrap_or_default();
    let line: Option<String> = stack
        .split_once(&format!("{id}.js:"))
        .map(|(_, rest)| rest.chars().take_while(char::is_ascii_digit).collect())
        .filter(|line: &String| !line.is_empty());
    match line {
        Some(line) => format!("{name}: {message} (line {line})"),
        None => format!("{name}: {message}"),
    }
}

/// Counts the time spent in the engine.
#[derive(Default)]
struct Meter {
    used: Cell<Duration>,
    /// Set while the engine runs.
    since: RefCell<Option<Instant>>,
}

impl Meter {
    fn exceeded(&self) -> bool {
        self.used.get() + self.since.borrow().map_or(Duration::ZERO, |since| since.elapsed()) > CPU_LIMIT
    }

    /// Runs `future`; `None` once its polls took more than [`CPU_LIMIT`].
    async fn watch<F: Future>(&self, future: F) -> Option<F::Output> {
        let mut future = pin!(future);
        poll_fn(|cx| {
            self.since.replace(Some(Instant::now()));
            let polled = future.as_mut().poll(cx);
            let elapsed = self.since.take().map_or(Duration::ZERO, |since| since.elapsed());
            self.used.set(self.used.get() + elapsed);
            if self.exceeded() { Poll::Ready(None) } else { polled.map(Some) }
        })
        .await
    }
}
