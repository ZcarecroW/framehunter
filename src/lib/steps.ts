import type { IniFile } from '@/bindings/IniFile'
import type { Step } from '@/bindings/Step'
import type { Target } from '@/bindings/Target'

type Translate = (key: string, named?: Record<string, unknown>) => string

export const fileNames: Record<IniFile, string> = {
  engine: 'Engine.ini',
  input: 'Input.ini',
  gameUserSettings: 'GameUserSettings.ini',
  deviceProfiles: 'DeviceProfiles.ini',
  scalability: 'Scalability.ini',
}

/** A step of the catalogue as the line it writes. */
export function stepText(step: Step, t: Translate): string {
  if (step.engine) return `Engine.ini: ${step.engine}=${step.to}`
  if (step.setting) return `GameUserSettings.ini: ${step.setting}=${step.to}`
  if (step.profile) return `DeviceProfiles.ini: ${step.profile}=${step.to}`
  if (step.menu) return `${t('switches.inMenu')}: ${step.menu}=${step.to}`
  return step.system ? `${t(`switches.system.${step.system}`)}: ${step.to}` : step.to
}

/** Where a change happens, and what is changed there. */
export function targetText(target: Target, t: Translate): { place: string; name: string } {
  switch (target.kind) {
    case 'ini':
      return { place: fileNames[target.file], name: target.key }
    case 'profile':
      return { place: fileNames.deviceProfiles, name: target.variable }
    case 'graphics':
      return { place: t('switches.inMenu'), name: target.option }
    case 'system':
      return { place: t('switches.outsidePlace'), name: t(`switches.system.${target.setting}`) }
  }
}
