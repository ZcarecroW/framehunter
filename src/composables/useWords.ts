import { useI18n } from 'vue-i18n'
import type { Choice } from '@/bindings/Choice'
import type { Tweak } from '@/bindings/Tweak'
import type { Variant } from '@/bindings/Variant'
import type { Words } from '@/bindings/Words'

/** Texts that come from Rust in both languages, and numbers and dates as people write them. */
export function useWords() {
  const { t, te, locale } = useI18n()

  const say = (words: Words) => (locale.value === 'de' ? words.de : words.en)

  /** Levels have the names of the game's own menu. */
  const level = (name: string) => (te(`level.${name}`) ? t(`level.${name}`) : name)

  function variantName(variant: Variant, value?: number | null) {
    if (variant.input) return value == null ? t('level.own') : t('switches.fps', { n: value })
    if (variant.name) return say(variant.name)
    const step = variant.steps[0]
    return step?.menu ? level(step.to) : t('switches.on')
  }

  function choiceName(tweak: Tweak, choice: Choice) {
    const variant = tweak.variants.find((one) => one.id === choice.variant)
    return variant ? variantName(variant, choice.value) : choice.variant
  }

  const number = (value: number, digits = 0) =>
    new Intl.NumberFormat(locale.value, { maximumFractionDigits: digits, minimumFractionDigits: digits }).format(value)

  function bytes(value: number) {
    const units = ['byte', 'kilobyte', 'megabyte', 'gigabyte'] as const
    let index = 0
    while (value >= 1000 && index < units.length - 1) {
      value /= 1024
      index++
    }
    const digits = index > 1 && value < 10 ? 1 : 0
    return new Intl.NumberFormat(locale.value, { style: 'unit', unit: units[index]!, maximumFractionDigits: digits }).format(value)
  }

  /** `seconds` since 1970. */
  const date = (seconds: number, withTime = true) =>
    new Intl.DateTimeFormat(locale.value, { dateStyle: 'medium', ...(withTime ? { timeStyle: 'short' } : {}) }).format(seconds * 1000)

  function ago(seconds: number) {
    const past = Math.round(Date.now() / 1000) - seconds
    const steps = [
      [60, 'second', 1],
      [3600, 'minute', 60],
      [86_400, 'hour', 3600],
      [30 * 86_400, 'day', 86_400],
    ] as const
    const step = steps.find(([limit]) => past < limit)
    if (!step) return date(seconds, false)
    return new Intl.RelativeTimeFormat(locale.value, { numeric: 'auto' }).format(-Math.floor(past / step[2]), step[1])
  }

  /** `3:07`, `1:02:09` */
  function duration(seconds: number) {
    const total = Math.round(seconds)
    const parts = [Math.floor(total / 3600), Math.floor((total % 3600) / 60), total % 60]
    if (parts[0] === 0) parts.shift()
    return parts.map((part, i) => (i ? String(part).padStart(2, '0') : part)).join(':')
  }

  return { say, level, variantName, choiceName, number, bytes, date, ago, duration }
}
