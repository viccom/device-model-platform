import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const css = readFileSync(resolve(process.cwd(), 'src/styles.css'), 'utf8')

function block(selector: string): string {
  const start = css.indexOf(selector)
  expect(start).toBeGreaterThanOrEqual(0)
  const open = css.indexOf('{', start)
  const close = css.indexOf('}', open)
  return css.slice(open, close)
}

function token(source: string, name: string): string {
  const match = source.match(new RegExp(`${name}:\\s*(#[0-9a-fA-F]{6})`))
  if (!match) throw new Error(`missing token ${name}`)
  return match[1]
}

function luminance(hex: string): number {
  const channels = hex
    .slice(1)
    .match(/.{2}/g)!
    .map((value) => parseInt(value, 16) / 255)
    .map((value) => (value <= 0.03928 ? value / 12.92 : Math.pow((value + 0.055) / 1.055, 2.4)))
  return 0.2126 * channels[0] + 0.7152 * channels[1] + 0.0722 * channels[2]
}

function contrast(first: string, second: string): number {
  const [high, low] = [luminance(first), luminance(second)].sort((a, b) => b - a)
  return (high + 0.05) / (low + 0.05)
}

describe('color contrast', () => {
  it('keeps primary buttons and status toasts at WCAG AA in both themes', () => {
    for (const source of [block(':root'), block('[data-theme="dark"]')]) {
      const foreground = token(source, '--on-primary')
      expect(contrast(foreground, token(source, '--primary'))).toBeGreaterThanOrEqual(4.5)
      expect(contrast(foreground, token(source, '--success'))).toBeGreaterThanOrEqual(4.5)
      expect(contrast(foreground, token(source, '--danger'))).toBeGreaterThanOrEqual(4.5)
      expect(contrast(token(source, '--muted'), token(source, '--surface'))).toBeGreaterThanOrEqual(4.5)
      expect(contrast(token(source, '--faint'), token(source, '--surface'))).toBeGreaterThanOrEqual(4.5)
    }
  })
})
