import type {Command} from './flightCommandModel';
export type CommandView={id:number;session:number;kind:string;status:string;reason:string|null;armed:boolean;mode:string;model_applied:boolean};
const commands:Command[]=['ARM','DISARM','TAKEOFF','HOLD','LAND','RETURN','MANUAL','MODE'];
const descriptions:Record<string,string>={REQUESTED:'요청됨',VALIDATING:'권한 및 조건 확인 중',PENDING:'모의 응답 대기',ACKNOWLEDGED:'모의 승인 · 상태 확인 대기',REJECTED:'모의 거부',TIMEOUT:'시간 초과',CANCELLED:'취소됨',COMPLETED:'모의 상태 확인 완료',FAILED:'실패'};
export function SimulationCommands({ticket,authority,command,onRequest}:{ticket:number|null;authority:string;command:CommandView|null;onRequest:(kind:Command)=>void}) {
 const active=ticket!==null && authority==='SIMULATION CONTROL';
 const busy=!!command&&['REQUESTED','VALIDATING','PENDING','ACKNOWLEDGED'].includes(command.status);
 const uncertain=!!command && command.model_applied && ['TIMEOUT','CANCELLED','FAILED'].includes(command.status);
 return <section className="manual-preview" aria-label="시뮬레이션 명령 상태"><h2>개발용 가상 명령</h2><p>백엔드 메모리 모델 전용 · 실제 기체와 무관 · 비행 물리 시뮬레이션 아님</p><p>권한: {active?'SIMULATION':'CONTROL_LOCKED'} · 명령: {command?.kind||'없음'} · 상태: {command?.status||'LOCKED'}</p><p>{uncertain?'결과 확인 불가 · 모의 모델에 반영된 뒤 상태 확인이 중단됐습니다.':command ? (descriptions[command.status]||'결과 확인 불가') : '명령 없음'}</p><p>가상 ARM: {command ? (command.armed?'ARMED':'DISARMED') : '확인 불가'} · 가상 모드: {command?.mode||'확인 불가'} {command?.reason||''}</p><div>{commands.map(c=><button className="connection-button" key={c} disabled={!active||busy} onClick={()=>onRequest(c)}>{c}</button>)}</div><small>모의 승인은 수락일 뿐입니다. 별도 모델 관찰 뒤에 완료를 표시합니다. 실제 비행 명령은 잠겨 있습니다.</small></section>;
}
