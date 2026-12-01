import { ArrowLeft, ClipboardPaste } from 'lucide-react'
import { useState } from 'react'
import type { ReactNode } from 'react'
import { api } from '../services/actions'
import { message } from '../services/ipc'
import { validCredential } from '../services/credential'

export type Notify = (text: string) => void
export type Run = (job: () => Promise<unknown>, success?: string) => Promise<void>
export function useActions() {
  const [notice, setNotice] = useState('')
  const run: Run = async (job, success) => {
    try {
      await job()
      if (success) setNotice(success)
    } catch (error) {
      setNotice(message(error))
    }
  }
  return { notice, setNotice, run }
}
export function Page({
  title,
  back,
  action,
  children,
}: {
  title: string
  back: () => void
  action?: ReactNode
  children: ReactNode
}) {
  return (
    <section className="page">
      <header className="page-head">
        <button type="button" className="icon-btn" aria-label="返回" onClick={back}>
          <ArrowLeft />
        </button>
        <h1>{title}</h1>
        {action}
      </header>
      <div className="page-scroll">{children}</div>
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
  const invalid = !!value && !validCredential(value)
  return (
    <div className="field">
      <label htmlFor="credential">
        连接凭据 <span lang="en">Credential</span>
      </label>
      <div className={'credential-box' + (invalid ? ' invalid' : '')}>
        <input
          id="credential"
          type="password"
          placeholder="粘贴管理员提供的凭据"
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
          onClick={() => void run(async () => change(await api.paste()))}
        >
          <ClipboardPaste size={16} />
          粘贴
        </button>
      </div>
      {invalid && (
        <small className="error" id="key-error">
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
