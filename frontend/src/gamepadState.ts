// Input observation only. These values are never used as control axes.
export type GamepadSnapshot = {index:number; name:string; axes:number[]; buttons:number[]; neutral:boolean};
export function gamepadSnapshots(pads: ArrayLike<Gamepad|null>): GamepadSnapshot[] {
  return Array.from(pads).filter((pad): pad is Gamepad => !!pad && pad.connected).slice(0,4).map(pad=>{
    const axes=Array.from(pad.axes).slice(0,8).map(v=>Number.isFinite(v)?Math.max(-1,Math.min(1,v)):0);
    const buttons=Array.from(pad.buttons).slice(0,24).map(b=>Number.isFinite(b.value)?Math.max(0,Math.min(1,b.value)):0);
    const valid=(pad.axes.length>0 || pad.buttons.length>0) && pad.axes.every(Number.isFinite) && pad.buttons.every(b=>Number.isFinite(b.value));
    return {index:pad.index,name:pad.id.slice(0,120)||'이름 미제공',axes,buttons,neutral:valid && pad.axes.every(v=>Math.abs(v)<=0.1) && pad.buttons.every(b=>!b.pressed && b.value<=0.1)};
  });
}
