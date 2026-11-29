import {strict as assert} from 'node:assert';
import {parameterValue} from '../src/parameterValues.ts';
const p={kind:6,bits:4294967294};
assert.equal(parameterValue(p,'0x10'),'-2');
assert.match(parameterValue(p,null),/인코딩 미확인/);
assert.match(parameterValue(p,'0x20010'),/인코딩 미확인/);
assert.equal(parameterValue({kind:9,bits:1069547520},null),'1.5');
assert.equal(parameterValue({kind:6,bits:1065353216},'0x20000'),'1 · C 변환');
