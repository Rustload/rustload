/** The six looks of the interface; colours in `app.css`, first paint in `public/theme-init.js`. */
export const VARIANTS = [
  { id: 'rust', dark: false, flow: '#bf4417', ground: '#ffffff', row: '#eff1f1', ink: '#191512' },
  { id: 'cobalt', dark: false, flow: '#2348c5', ground: '#ffffff', row: '#ebeff8', ink: '#10172b' },
  { id: 'verdigris', dark: false, flow: '#0b6a58', ground: '#fcfdf9', row: '#e8ede3', ink: '#13201b' },
  { id: 'ember', dark: true, flow: '#ab3f16', ground: '#17110f', row: '#261c18', ink: '#f5eeea' },
  { id: 'abyss', dark: true, flow: '#0c6d7c', ground: '#0a1416', row: '#15262a', ink: '#e8f2f3' },
  { id: 'violet', dark: true, flow: '#6040c4', ground: '#13101c', row: '#221c31', ink: '#f1eef8' },
] as const

export type Variant = (typeof VARIANTS)[number]
export type LightVariant = Extract<Variant, { dark: false }>['id']
export type DarkVariant = Extract<Variant, { dark: true }>['id']

export function variant(id: string): Variant {
  return VARIANTS.find((v) => v.id === id) ?? VARIANTS[0]
}

export function lightVariant(id: string | null | undefined): LightVariant {
  const found = VARIANTS.find((v) => v.id === id)
  return found && !found.dark ? found.id : 'rust'
}

export function darkVariant(id: string | null | undefined): DarkVariant {
  const found = VARIANTS.find((v) => v.id === id)
  return found?.dark ? found.id : 'ember'
}
