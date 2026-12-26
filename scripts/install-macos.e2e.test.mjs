import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, mkdirSync, writeFileSync, readFileSync, existsSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const installer = new URL("./install-macos.sh", import.meta.url).pathname;
const sha = "a".repeat(40);
const {identifier} = JSON.parse(readFileSync(new URL("../src-tauri/tauri.conf.json", import.meta.url),"utf8"));
function stub(bin, name, body) {
  writeFileSync(join(bin,name), "#!/bin/sh\n" + body + "\n", {mode:0o755});
}
function fixture({locked=true,running=false}={}) {
  const root=mkdtempSync(join(tmpdir(),"la-source-install-"));
  const home=join(root,"home"), tmp=join(root,"tmp"), bin=join(root,"bin");
  const project=join(root,"fixture","source");
  for(const folder of [home,tmp,bin,join(project,"src-tauri")]) mkdirSync(folder,{recursive:true});
  writeFileSync(join(project,"package.json"), JSON.stringify({scripts:{build:"stub"}}));
  writeFileSync(join(project,"src-tauri","tauri.conf.json"), '{"version":"0.1.0"}');
  if(locked) writeFileSync(join(project,"package-lock.json"),"{}");
  const commitResponse=join(root,"commit-response.json");
  writeFileSync(commitResponse,JSON.stringify({sha}));
  const archive=join(root,"source.tar.gz");
  const packed=spawnSync("tar",["-czf",archive,"-C",join(root,"fixture"),"source"],{encoding:"utf8"});
  assert.equal(packed.status,0,packed.stderr);

  stub(bin,"uname",'if [ "$1" = -s ]; then echo Darwin; else echo arm64; fi');
  stub(bin,"sw_vers",'echo 14.0');
  stub(bin,"xcrun",[
    'if [ "$1" = --find ]; then echo /usr/bin/swiftc; exit 0; fi',
    'if [ "$1" = lipo ]; then exit 0; fi',
    'exit 5',
  ].join("\n"));
  stub(bin,"cargo",'echo "cargo 1.90.0"');
  stub(bin,"rustc",'echo "rustc 1.90.0"');
  stub(bin,"pgrep",`exit ${running?0:1}`);
  stub(bin,"ditto",'mkdir -p "$2"\ncp -R "$1"/. "$2"/');
  stub(bin,"npm",[
    'echo "$1" >> "$TEST_NPM_LOG"',
    'if [ "$1" = install ] || [ "$1" = ci ]; then exit 0; fi',
    'if [ "$1" = run ] && [ "$2" = build ]; then',
    '  base="src-tauri/target/release/bundle/macos/ViaAnything.app/Contents"',
    '  mkdir -p "$base/MacOS" "$base/Resources/bin"',
    '  touch "$base/MacOS/viaanything" "$base/Resources/bin/viaanything-macos-helper"',
    '  exit 0',
    'fi',
    'exit 9',
  ].join("\n"));
  stub(bin,"curl",[
    'output=""; url=""; prev=""',
    'for value in "$@"; do',
    '  if [ "$prev" = --output ]; then output="$value"; fi',
    '  case "$value" in https://*) url="$value";; esac',
    '  prev="$value"',
    'done',
    'case "$url" in',
    '  https://api.github.com/*) cp "$TEST_COMMIT_RESPONSE" "$output";;',
    '  https://codeload.github.com/*) cp "$TEST_ARCHIVE" "$output";;',
    '  *) echo "UNEXPECTED_EXTERNAL_URL: $url" >&2; exit 98;;',
    'esac',
  ].join("\n"));
  const npmLog=join(root,"npm.log");
  return {root,home,npmLog,env:{...process.env,TEST_NPM_LOG:npmLog,HOME:home,TMPDIR:tmp,PATH:bin+":"+process.env.PATH,TEST_ARCHIVE:archive,TEST_SHA:sha,TEST_COMMIT_RESPONSE:commitResponse}};
}
describe("complete Agent bootstrap path without actual network/privilege changes",()=>{
  it("installs and verifies APP, records immutable SHA, preserves settings and backs up on retry",()=>{
    const {root,home,npmLog,env}=fixture();
    try {
      const support=join(home,"Library","Application Support");
      // Where the app keeps its settings: app_config_dir() of the bundle identifier.
      const settings=join(support,identifier,"state.json");
      mkdirSync(join(support,identifier),{recursive:true});
      writeFileSync(settings,'{"schemaVersion":1,"profiles":[],"apps":[]}');
      const builds=join(home,"Library","Caches","ViaAnything","installer","build");
      for(const name of ["b".repeat(40),"notes"]) mkdirSync(join(builds,name),{recursive:true});
      const run=()=>spawnSync("bash",[installer,"--install","--yes","--no-launch"],{env,encoding:"utf8",timeout:20000});
      const first=run();
      assert.equal(first.status,0,first.stderr);
      assert.match(first.stderr,/SUCCESS\[INSTALLED\]/);
      const apps=join(home,"Applications"),contents=join(apps,"ViaAnything.app","Contents");
      assert.equal(existsSync(join(contents,"MacOS","viaanything")),true);
      assert.equal(existsSync(join(contents,"Resources","bin","viaanything-macos-helper")),true);
      const receipt=readFileSync(join(support,"ViaAnything","installer","install-receipt.txt"),"utf8");
      assert.ok(receipt.includes("commit="+sha));
      assert.equal(readFileSync(npmLog,"utf8"),"ci\nrun\n");
      // Only build folders of other versions are removed.
      assert.deepEqual(readdirSync(builds).sort(),[sha,"notes"]);
      const second=run();
      assert.equal(second.status,0,second.stderr);
      assert.match(second.stderr,/Previous app backup/);
      assert.ok(readdirSync(apps).some(x=>x.startsWith("ViaAnything.backup.")&&x.endsWith(".app")));
      assert.equal(readFileSync(settings,"utf8"),'{"schemaVersion":1,"profiles":[],"apps":[]}');
    } finally {rmSync(root,{recursive:true,force:true});}
  });
  it("asks to quit a running app before downloading or building anything",()=>{
    const {root,home,npmLog,env}=fixture({running:true});
    try {
      const result=spawnSync("bash",[installer,"--install","--yes","--no-launch"],{env,encoding:"utf8",timeout:20000});
      assert.equal(result.status,20,result.stderr);
      assert.match(result.stderr,/APP_IS_RUNNING/);
      assert.doesNotMatch(result.stderr,/Downloading/);
      assert.equal(existsSync(npmLog),false);
      assert.equal(existsSync(join(home,"Applications")),false);
    } finally {rmSync(root,{recursive:true,force:true});}
  });
  it("rejects changed commits and archive hashes before invoking npm",()=>{
    const {root,env,npmLog}=fixture();
    try {
      for(const [ref,digest,reason] of [["b".repeat(40),"","REF_MISMATCH"],["main","0".repeat(64),"SOURCE_CHECKSUM_MISMATCH"]]){
        const run=spawnSync("bash",[installer,"--install","--yes","--no-launch","--ref",ref],{
          env:{...env,VIA_SOURCE_SHA256:digest},encoding:"utf8",timeout:20000});
        assert.equal(run.status,23,run.stderr);
        assert.ok(run.stderr.includes(reason),run.stderr);
        assert.equal(existsSync(npmLog),false);
      }
    } finally {rmSync(root,{recursive:true,force:true});}
  });
  it("still installs a version without lock files, and says so",()=>{
    const {root,npmLog,env}=fixture({locked:false});
    try {
      const result=spawnSync("bash",[installer,"--install","--yes","--no-launch"],{env,encoding:"utf8",timeout:20000});
      assert.equal(result.status,0,result.stderr);
      assert.equal(readFileSync(npmLog,"utf8"),"install\nrun\n");
      assert.match(result.stderr,/no lock file/);
    } finally {rmSync(root,{recursive:true,force:true});}
  });
});
