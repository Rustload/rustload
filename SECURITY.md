# Security policy

## Supported versions

Security fixes go into the latest release only. Upgrade to it before reporting a problem: the
`latest` Docker tag always follows it.

## Reporting a vulnerability

Please do **not** open a public issue for security problems. Report them privately with
[this form](https://github.com/rustload/rustload/security/advisories/new) (GitHub's
[private vulnerability reporting](https://docs.github.com/en/code-security/security-advisories/guidance-on-reporting-and-writing/privately-reporting-a-security-vulnerability)),
with a description, the affected version and, if possible, steps to reproduce. You should get an
answer within a week. Once a fix is released, the advisory is published with credit to the
reporter, unless you prefer to stay anonymous.

## Deployment advice

This page follows the `main` branch: some of it may only apply to the next version.

- Keep the login enabled unless an authenticating reverse proxy sits in front of Rustload. Without it
  (`RUSTLOAD_AUTH=false`), Rustload only answers to local names and to those you list in
  `RUSTLOAD_ALLOWED_HOSTS`.
- Create the administrator right after the first start, before the port is open to the internet, or set `RUSTLOAD_ADMIN_USER` and
  `RUSTLOAD_ADMIN_PASSWORD`. From outside the local network, creating it takes the setup code printed
  in the log.
- Behind a reverse proxy, set `RUSTLOAD_TRUSTED_PROXIES` to its address so that failed logins are
  limited per client.
- Serve it over HTTPS when it is reachable from the internet, and set `RUSTLOAD_SECURE_COOKIES=true`.
- Treat the API key like a password; regenerate it in *Settings › Connections* if it leaks. It can
  add downloads and read the logs, but not change settings, categories, accounts or plugins.
- Keep the config folder and backups private: they hold your API keys and passwords. Only restore a
  backup you trust, and review the commands Rustload lists as not restored before entering them again.
- Click'n'Load accepts unauthenticated requests by design (that is how the protocol works): only
  enable it when you use it, and do not expose port 9666 to the internet.
- Hooks run shell commands with the permissions of the Rustload process: only configure commands
  you trust.
- Plugins run in a sandbox (see [docs/plugins.md](docs/plugins.md#safety-and-limits)) but see your
  links and the settings you give them: only install those you trust.
