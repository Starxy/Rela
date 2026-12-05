import { ArrowLeft, Check, ClipboardPaste } from 'lucide-react'
import { useCallback, useEffect, useRef, useState } from 'react'
import type { ReactNode } from 'react'
import { api } from '../services/actions'
import { message } from '../services/ipc'
import { validCredential } from '../services/credential'

export interface Notice {
  id: number
  text: string
  error?: boolean
}
export type Notify = (text: string, error?: boolean) => void
export type Run = (job: () => Promise<unknown>, success?: string) => Promise<void>
export function useActions() {
  const [notice, setNotice] = useState<Notice | null>(null)
  const seq = useRef(0)
  const notify: Notify = useCallback((text, error = false) => {
    seq.current += 1
    setNotice({ id: seq.current, text, error })
  }, [])
  const clearNotice = useCallback(() => setNotice(null), [])
  const run: Run = useCallback(async (job, success) => {
    try {
      await job()
      if (success) notify(success, false)
    } catch (error) {
      notify(message(error), true)
    }
  }, [notify])
  return { notice, notify, clearNotice, run }
}
export function Page({
  title,
  back,
  action,
  footer,
  children,
}: {
  title: string
  back: () => void
  action?: ReactNode
  footer?: ReactNode
  children: ReactNode
}) {
  const heading = useRef<HTMLHeadingElement>(null)
  useEffect(() => { heading.current?.focus({ preventScroll: true }) }, [title])
  return (
    <section className="page">
      <header className="page-head">
        <button type="button" className="icon-btn" aria-label="返回" onClick={back}>
          <ArrowLeft size={18} aria-hidden="true" />
        </button>
        <h1 ref={heading} tabIndex={-1}>{title}</h1>
        {action}
      </header>
      <div className="page-scroll">{children}</div>
      {footer && <footer className="page-footer">{footer}</footer>}
    </section>
  )
}
export function CredentialField({
  value,
  change,
  run,
}: {
  value: string
  change: (s: string) => void
  run: Run
}) {
  const [pasting, setPasting] = useState(false)
  const invalid = !!value && !validCredential(value)
  return (
    <div className="field">
      <div className="field-heading">
        <label htmlFor="credential">连接凭据 <span lang="en">Credential</span></label>
        {value && !invalid && (
          <small className="valid-key" role="status">
            <Check size={14} aria-hidden="true" /> 格式正确
          </small>
        )}
      </div>
      <div className={'credential-box' + (invalid ? ' invalid' : '')}>
        <input
          id="credential"
          type="password"
          placeholder="粘贴个人连接凭据"
          value={value}
          autoComplete="off"
          spellCheck={false}
          aria-invalid={invalid}
          aria-describedby={invalid ? 'key-error' : undefined}
          onChange={(e) => change(e.target.value.trim())}
        />
        <button
          type="button"
          className="paste"
          aria-label="从剪贴板粘贴"
          disabled={pasting}
          onClick={() => {
            if (pasting) return
            setPasting(true)
            void run(async () => change((await api.paste()).trim())).finally(() => setPasting(false))
          }}
        >
          <ClipboardPaste size={16} aria-hidden="true" />
          粘贴
        </button>
      </div>
      {invalid && (
        <small className="error" id="key-error" role="status">
          凭据格式不正确，请确认已完整复制。
        </small>
      )}
    </div>
  )
}
export function Switch({
  name,
  checked,
  onChange,
}: {
  name: string
  checked: boolean
  onChange: (v: boolean) => void
}) {
  return (
    <label className="switch-row">
      <span>{name}</span>
      <input
        type="checkbox"
        role="switch"
        checked={checked}
        onChange={(e) => onChange(e.target.checked)}
      />
    </label>
  )
}
export function lines(value: string) {
  return value
    .split(/\r?\n/)
    .map((s) => s.trim())
    .filter(Boolean)
}
