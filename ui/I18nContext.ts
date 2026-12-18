import { createContext, useContext } from 'react'
import type { Language } from './types'
import { getDict, type Dict } from './i18n'

type I18nValue = { lang: Language; t: Dict }

export const I18nContext = createContext<I18nValue>({ lang: 'id', t: getDict('id') })

export function useI18n(): I18nValue {
  return useContext(I18nContext)
}
