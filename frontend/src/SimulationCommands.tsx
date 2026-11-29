import type {Command} from './flightCommandModel';
export type CommandView={id:number;session:number;kind:string;status:string;reason:string|null;armed:boolean;mode:string};
const commands:Command[]=['ARM','DISARM','TAKEOFF','HOLD','LAND','RETURN','MANUAL','MODE'];
export function SimulationCommands({ticket,command,onRequest}:{ticket:number|null;command:CommandView|null;onRequest:(kind:Command)=>void}) {
 const active=ticket!==null;
 const busy=!!command&&['REQUESTED','VALIDATING','PENDING','ACKNOWLEDGED'].includes(command.status);
 return <section className="manual-preview" aria-label="시뮬레이션 명령 상태"><h2>개발용 가상 명령</h2><p>백엔드 메모리 모델 전용 · 실제 기체와 무관 · 비행 물리 시뮬레이션 아님</p><p>권한: {active?'SIMULATION':'CONTROL_LOCKED'} · 명령: {command?.kind||'없음'} · 상태: {command?.status||'LOCKED'}</p><p>가상 ARM: {command ? (command.armed?'ARMED':'DISARMED') : '확인 불가'} · 가상 모드: {command?.mode||'확인 불가'} {command?.reason||''}</p><div>{commands.map(c=><button className="connection-button" key={c} disabled={!active||busy} onClick={()=>onRequest(c)}>{c}</button>)}</div><small>ACK는 수락일 뿐입니다. 별도 모델 관찰 뒤에 완료를 표시합니다. 실제 비행 명령은 잠겨 있습니다.</small></section>;
}
