import {useEffect,useState} from 'react';
import {begin,locked,request,revoke,transition,type Command} from './flightCommandModel';
const commands:Command[]=['ARM','DISARM','TAKEOFF','HOLD','LAND','RETURN','MANUAL','MODE'];
export function SimulationCommands({ticket}:{ticket:number|null}) {
 const [state,setState]=useState(locked);
 useEffect(()=>{setState(ticket===null?revoke:()=>begin(ticket));},[ticket]);
 useEffect(()=>{if(ticket===null)return; const timer=window.setInterval(()=>setState(s=>transition(s,ticket,'tick',performance.now())),100);return()=>clearInterval(timer);},[ticket]);
 const action=(a:'validate'|'submit'|'ack'|'observe'|'reject'|'fail'|'cancel')=>{if(ticket!==null)setState(s=>transition(s,ticket,a,performance.now()));};
 const active=ticket!==null&&state.ticket===ticket&&state.authority==='SIMULATION';
 return <section className="manual-preview" aria-label="시뮬레이션 명령 상태"><h2>시뮬레이션 명령 상태 연습</h2><p>메모리 상태 전환만 수행합니다. 실제 기체 또는 가상 위치에 명령을 보내지 않습니다.</p><p>권한: {active?'SIMULATION':'CONTROL_LOCKED'} · 명령: {state.command||'없음'} · 상태: {state.status}</p><div>{commands.map(c=><button className="connection-button" key={c} disabled={!active||['REQUESTED','VALIDATING','PENDING','ACKNOWLEDGED'].includes(state.status)} onClick={()=>{if(ticket!==null)setState(s=>request(s,ticket,c,performance.now()));}}>{c}</button>)}</div><p>모의 응답: {(['validate','submit','ack','observe','reject','fail','cancel'] as const).map(a=><button className="connection-button" key={a} disabled={!active} onClick={()=>action(a)}>{a}</button>)}</p><small>ACK는 수락일 뿐 동작 완료가 아닙니다. 완료는 별도 모의 관찰입니다. 실제 비행 명령은 잠겨 있습니다.</small></section>;
}
