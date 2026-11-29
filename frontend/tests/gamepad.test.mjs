import {strict as assert} from 'node:assert';
import {gamepadSnapshots} from '../src/gamepadState.ts';
const pad={index:0,id:'Test controller',connected:true,axes:[0.05,0],buttons:[{value:0,pressed:false}]};
assert.equal(gamepadSnapshots([null,pad])[0].neutral,true);
assert.equal(gamepadSnapshots([{...pad,axes:[0.8,0]}])[0].neutral,false);
assert.equal(gamepadSnapshots([{...pad,buttons:[{value:1,pressed:true}]}])[0].neutral,false);
assert.equal(gamepadSnapshots([{...pad,axes:[NaN]}])[0].neutral,false);
assert.deepEqual(gamepadSnapshots([{...pad,connected:false}]),[]);
assert.equal(gamepadSnapshots([pad])[0].name,'Test controller');
