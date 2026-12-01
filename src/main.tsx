import { createRoot } from 'react-dom/client'
import logo from '../assets/rela.svg'
import { useRelaState } from './state/useRelaState'
function Welcome() {
  const { data, error } = useRelaState()
  return <main><img src={logo} alt="" width="48"/><h1>欢迎使用 Rela</h1>
    <p>{error || (data ? '接入实验室网络 ' + data.effective.network : '正在读取本机配置…')}</p></main>
}
createRoot(document.getElementById('root')!).render(<Welcome />)
