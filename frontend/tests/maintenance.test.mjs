import { test } from 'node:test';
import assert from 'node:assert/strict';
import { build } from 'esbuild';
import { mkdtemp, writeFile, rm } from 'node:fs/promises';
import { pathToFileURL } from 'node:url';
import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';

test('maintenance does not claim motor status or enable real motor testing', async () => {
  const dir = await mkdtemp('node_modules/.firescene-test-');
  try {
    const result = await build({entryPoints:['src/Maintenance.tsx'],bundle:true,write:false,platform:'node',format:'esm',external:['react','react/jsx-runtime']});
    const path=`${dir}/maintenance.mjs`; await writeFile(path,result.outputFiles[0].text);
    const {Maintenance,sameSession}=await import(pathToFileURL(`${process.cwd()}/${path}`));
    const connection={phase:'DISCONNECTED',source:'OFFLINE',port:null,error:null,last_heartbeat_ms:null,vehicle:null};
    const html=renderToStaticMarkup(React.createElement(Maintenance,{connection}));
    for (const text of ['OFFLINE','모터별 진단','상태 확인 불가','실제 모터 시험 잠김']) {
      assert.ok(html.includes(text),text);
    }
    assert.match(html,/<button[^>]*disabled[^>]*>실제 모터 시험 잠김<\/button>/);
    assert.ok(html.includes('실제 시험 결과가 아닙니다'));
    const live={...connection,phase:'CONNECTED',session_id:9};
    assert.equal(sameSession(live,9),true);
    assert.equal(sameSession(live,8),false);
    assert.equal(sameSession({...live,session_id:undefined},9),false);
    assert.equal(sameSession({...live,phase:'CONNECTION_LOST'},9),false);
  } finally { await rm(dir,{recursive:true,force:true}); }
});
