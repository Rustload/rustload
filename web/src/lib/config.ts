import { i18n } from '$lib/i18n/index.svelte'

/** Public project links shown in Settings › System. */
export const PROJECT_URL = 'https://github.com/rustload/rustload'
export const ISSUES_URL = `${PROJECT_URL}/issues`
export const SUPPORT_URL = 'https://ko-fi.com/xfrg73'
/** A page of the documentation (built from docs/, see site/), in the language of the interface. */
export const docs = (page = '') =>
  `https://rustload.github.io/rustload/docs/${i18n.locale === 'fr' ? 'fr/' : ''}${page}`
