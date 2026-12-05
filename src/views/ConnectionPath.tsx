import { Check } from 'lucide-react'
import type { Stage } from '../types/protocol'

const stops = ['服务', '节点', '地址', '网卡']
// The engine checks these prerequisites in order. A stopped or failed snapshot
// does not identify an active step, so it clears the entire path.
const position: Record<Stage, number> = {
  idle: -1, deploying: 0, starting: 0, connecting_peer: 1, acquiring_ip: 2,
  waiting_tun: 3, connected: stops.length, stopping: -1, failed: -1,
}

export function ConnectionPath({ stage }: { stage: Stage }) {
  const step = position[stage]
  return (
    <ol className="connection-path" aria-label="连接通路">
      {stops.map((label, index) => {
        const done = index < step
        const current = index === step
        return (
          <li key={label} className={done ? 'complete' : current ? 'current' : undefined}
              aria-current={current ? 'step' : undefined}>
            {index > 0 && <span className="wire" aria-hidden="true" />}
            <span className="socket" aria-hidden="true">
              {done ? <Check size={12} strokeWidth={2.8} /> : <span className="contacts" />}
            </span>
            <span>{label}<span className="sr-only">{done ? '已就绪' : current ? '处理中' : '未确认'}</span></span>
          </li>
        )
      })}
    </ol>
  )
}
