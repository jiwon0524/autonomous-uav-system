import {useEffect,useState} from 'react';
import {gamepadSnapshots,type GamepadSnapshot} from './gamepadState';

export function GamepadDiagnostics() {
 const [status,setStatus]=useState<'unsupported'|'ready'|'error'>('ready');
 const [pads,setPads]=useState<GamepadSnapshot[]>([]);
 useEffect(()=>{
  if(typeof navigator.getGamepads!=='function'){setStatus('unsupported');return;}
  const poll=()=>{try{setPads(gamepadSnapshots(navigator.getGamepads()));setStatus('ready');}catch{setPads([]);setStatus('error');}};
  poll();const timer=window.setInterval(poll,250);
  return()=>window.clearInterval(timer);
 },[]);
 return <section aria-label="게임패드 입력 확인"><h3>게임패드 입력 확인</h3>
  <p>입력 확인 전용 · 게임패드는 가상 조종과 실제 기체에 연결되지 않습니다. 키보드만 가상 조종에 사용합니다.</p>
  {status==='unsupported'?<p>이 환경은 게임패드 API를 지원하지 않습니다.</p>:status==='error'?<p>게임패드 상태를 읽을 수 없습니다.</p>:pads.length===0?<p>게임패드 미연결 또는 접근 대기 · 장치를 연결하고 버튼을 누르세요.</p>:<ul>{pads.map(p=><li key={p.index}><strong>{p.name}</strong> · 연결됨 · {p.neutral?'중립':'입력 감지'}<br/>스틱 {p.axes.map((v,i)=>`${i+1}: ${v.toFixed(2)}`).join(' · ')||'없음'}<br/>버튼 {p.buttons.map((v,i)=>`${i+1}: ${v.toFixed(2)}`).join(' · ')||'없음'}</li>)}</ul>}
 </section>;
}
