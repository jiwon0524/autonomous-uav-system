// Simulation-only state model. This module has no transport or vehicle access.
export type Command = 'ARM'|'DISARM'|'TAKEOFF'|'HOLD'|'LAND'|'RETURN'|'MANUAL'|'MODE';
export type CommandStatus = 'LOCKED'|'REQUESTED'|'VALIDATING'|'REJECTED'|'PENDING'|'ACKNOWLEDGED'|'COMPLETED'|'FAILED'|'TIMEOUT'|'CANCELLED';
export type Authority = 'OFFLINE'|'READ_ONLY'|'SIMULATION'|'CONTROL_LOCKED'|'CONTROL_READY'|'CONTROL_ACTIVE'|'FAILSAFE';
export type State = {ticket:number|null; authority:Authority; command:Command|null; status:CommandStatus; deadline:number|null};
export const locked = ():State => ({ticket:null,authority:'CONTROL_LOCKED',command:null,status:'LOCKED',deadline:null});
export function begin(ticket:number):State { return {ticket,authority:'SIMULATION',command:null,status:'LOCKED',deadline:null}; }
export function revoke(state:State):State { return {...locked(),command:state.command,status:state.command?'CANCELLED':'LOCKED'}; }
export function request(state:State,ticket:number,command:Command,now:number):State {
 if(state.authority!=='SIMULATION'||state.ticket!==ticket||!Number.isFinite(now)||['REQUESTED','VALIDATING','PENDING','ACKNOWLEDGED'].includes(state.status)) return state;
 return {...state,command,status:'REQUESTED',deadline:now+5000};
}
export function transition(state:State,ticket:number,action:'validate'|'submit'|'ack'|'observe'|'reject'|'fail'|'cancel'|'tick',now:number):State {
 if(state.authority!=='SIMULATION'||state.ticket!==ticket||!Number.isFinite(now)) return state;
 if(state.deadline!==null&&now>=state.deadline&&['REQUESTED','VALIDATING','PENDING','ACKNOWLEDGED'].includes(state.status)) return {...state,status:'TIMEOUT',deadline:null};
 const next:Partial<Record<typeof action,Partial<Record<CommandStatus,CommandStatus>>>>={validate:{REQUESTED:'VALIDATING'},submit:{VALIDATING:'PENDING'},ack:{PENDING:'ACKNOWLEDGED'},observe:{ACKNOWLEDGED:'COMPLETED'},reject:{VALIDATING:'REJECTED',PENDING:'REJECTED'},fail:{PENDING:'FAILED',ACKNOWLEDGED:'FAILED'},cancel:{REQUESTED:'CANCELLED',VALIDATING:'CANCELLED',PENDING:'CANCELLED',ACKNOWLEDGED:'CANCELLED'}};
 const status=next[action]?.[state.status];return status?{...state,status,deadline:['COMPLETED','REJECTED','FAILED','CANCELLED'].includes(status)?null:state.deadline}:state;
}
