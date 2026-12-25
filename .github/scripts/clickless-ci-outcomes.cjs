// GitHub Actions owns the job verdict. Do not mask failures or emit step outputs.
const fs = require('node:fs');
const steps = JSON.parse(process.env.STEP_OUTCOMES);
const platform = process.env.RUNNER_PLATFORM;
const checks = [
  {"id":"checkout","label":"checkout","os":null,"deps":[],"conditional":false},
  {"id":"rust","label":"rust","os":null,"deps":["checkout"],"conditional":false},
  {"id":"linux_setup","label":"Install Linux desktop build dependencies","os":"runner.os == 'Linux'","deps":["checkout"],"conditional":false},
  {"id":"windows_runtime","label":"Install Windows App SDK runtime","os":"runner.os == 'Windows'","deps":["checkout"],"conditional":false},
  {"id":"platform_check","label":"Check clickless-platform without default features","os":null,"deps":["checkout","rust"],"conditional":false},
  {"id":"format","label":"Format check","os":null,"deps":["checkout","rust"],"conditional":false},
  {"id":"signing_fixture","label":"Check signing orchestration fixtures","os":"runner.os != 'Windows'","deps":["checkout"],"conditional":false},
  {"id":"homebrew","label":"Check Homebrew release updates","os":null,"deps":["checkout"],"conditional":false},
  {"id":"build","label":"Build","os":null,"deps":["checkout","rust"],"conditional":false},
  {"id":"clippy","label":"Clippy","os":null,"deps":["checkout","rust"],"conditional":false},
  {"id":"linux_installer","label":"Check desktop installer","os":"runner.os == 'Linux'","deps":["checkout","linux_setup"],"conditional":false},
  {"id":"mac_build","label":"Build macOS bundle","os":"runner.os == 'macOS'","deps":["checkout","rust"],"conditional":false},
  {"id":"mac_package","label":"Package macOS distribution archive & Homebrew verification","os":"runner.os == 'macOS'","deps":["mac_build"],"conditional":false},
  {"id":"test","label":"Test","os":null,"deps":["checkout","rust"],"conditional":false},
  {"id":"windows_cold","label":"Ten fresh WinUI cold-start acceptance runs","os":"runner.os == 'Windows'","deps":["checkout","rust","windows_runtime"],"conditional":false},
  {"id":"cold_evidence","label":"Retain cold-start regression evidence","os":"runner.os == 'Windows'","deps":[],"conditional":false},
  {"id":"linux_smoke","label":"Linux X11 overlay smoke test","os":"runner.os == 'Linux'","deps":["checkout","rust","linux_setup"],"conditional":false},
  {"id":"linux_budget","label":"Enforce CPU grid raster frame budget","os":"runner.os == 'Linux'","deps":["checkout","rust","linux_setup"],"conditional":false},
  {"id":"crate_archives","label":"Verify crate archives","os":null,"deps":["checkout","rust"],"conditional":false},
  {"id":"fuzz_nonwindows","label":"Slow canonical state and fuzz tests in release mode (non-Windows)","os":"runner.os != 'Windows'","deps":["checkout","rust"],"conditional":false},
  {"id":"semantic_archive","label":"Build feature-enabled Windows release archive and test extracted binaries","os":"runner.os == 'Windows'","deps":["checkout","rust","windows_runtime"],"conditional":false},
  {"id":"semantic_ui","label":"Verify WinUI and GPUI settings through independent UI Automation","os":"runner.os == 'Windows'","deps":["semantic_archive"],"conditional":false},
  {"id":"semantic_pe_audit","label":"Audit release PE dependencies and verify archive checksum","os":"runner.os == 'Windows'","deps":["semantic_archive"],"conditional":false},
  {"id":"semantic_scoop","label":"Install and uninstall audited candidate via isolated Scoop","os":"runner.os == 'Windows'","deps":["semantic_pe_audit"],"conditional":false},
  {"id":"semantic_winget","label":"Install and uninstall audited candidate via local WinGet manifest","os":"runner.os == 'Windows'","deps":["semantic_pe_audit"],"conditional":false},
  {"id":"winget_diagnostics","label":"Retain WinGet failure diagnostics","os":"runner.os == 'Windows'","deps":[],"conditional":true},
  {"id":"fuzz_windows","label":"Slow canonical state and fuzz tests in release mode (Windows)","os":"runner.os == 'Windows'","deps":["checkout","rust"],"conditional":false},
  {"id":"semantic_evidence","label":"Retain semantic release candidate and acceptance evidence","os":"runner.os == 'Windows'","deps":[],"conditional":false},
  {"id":"windows_package","label":"Build and package Windows portable archive","os":"runner.os == 'Windows'","deps":["checkout","rust"],"conditional":false},
  {"id":"linux_package","label":"Build and package Linux archive","os":"runner.os == 'Linux'","deps":["checkout","rust","linux_setup"],"conditional":false},
  {"id":"linux_desktop","label":"Launch installed Linux archive in private X11 session","os":"runner.os == 'Linux'","deps":["linux_package","linux_setup"],"conditional":false},
  {"id":"linux_logs","label":"linux_logs","os":"runner.os == 'Linux'","deps":[],"conditional":false},
  {"id":"python_setup","label":"python_setup","os":"runner.os == 'Windows'","deps":["checkout"],"conditional":false},
  {"id":"windows_audit","label":"Audit Windows portable ZIP imports","os":"runner.os == 'Windows'","deps":["windows_package","python_setup"],"conditional":false},
  {"id":"windows_audit_report","label":"windows_audit_report","os":"runner.os == 'Windows'","deps":["windows_audit"],"conditional":false},
  {"id":"windows_desktop","label":"Install portable Windows archive and capture desktop UI","os":"runner.os == 'Windows'","deps":["windows_audit","windows_runtime"],"conditional":false},
  {"id":"windows_desktop_report","label":"windows_desktop_report","os":"runner.os == 'Windows'","deps":[],"conditional":true},
  {"id":"linux_abi","label":"Record Linux release ELF ABI inventory","os":"runner.os == 'Linux'","deps":["linux_package"],"conditional":false},
  {"id":"linux_abi_report","label":"linux_abi_report","os":"runner.os == 'Linux'","deps":["linux_abi"],"conditional":false},
  {"id":"package_evidence","label":"Retain Windows or Linux package","os":"runner.os != 'macOS'","deps":[],"conditional":true},
  {"id":"mac_desktop","label":"Launch installed macOS app bundle in native WindowServer","os":"runner.os == 'macOS'","deps":["mac_package"],"conditional":false},
  {"id":"unix_desktop_report","label":"unix_desktop_report","os":"runner.os != 'Windows'","deps":[],"conditional":true},
  {"id":"mac_abi","label":"Inspect native macOS deployment targets and linked libraries","os":"runner.os == 'macOS'","deps":["mac_package"],"conditional":false},
  {"id":"mac_abi_report","label":"mac_abi_report","os":"runner.os == 'macOS'","deps":["mac_abi"],"conditional":false},
  {"id":"mac_evidence","label":"Retain native macOS bundle","os":"runner.os == 'macOS'","deps":["mac_package"],"conditional":false}
];
const records = checks.map(({id,label,os,deps,conditional}) => {
  const applicable = !os || (os.includes(' != ') !== os.endsWith("'" + platform + "'"));
  const outcome = steps[id]?.outcome ?? 'not-run';
  const required = [...deps];
  if (platform === 'Linux' && ['build','clippy','test','fuzz_nonwindows','platform_check'].includes(id)) required.push('linux_setup');
  if (id === 'package_evidence' && applicable) required.push(platform === 'Windows' ? 'windows_package' : 'linux_package');
  const blockedBy = required.filter(dep => steps[dep]?.outcome !== 'success');
  const state = outcome === 'failure' ? 'FAIL' : outcome === 'success' ? 'PASS' :
    !applicable ? 'NOT_APPLICABLE' : outcome === 'cancelled' ? 'CANCELLED' :
    blockedBy.length ? 'BLOCKED' : conditional ? 'NOT_REQUIRED' : 'NOT_RUN';
  return {id,label,state,outcome,blockedBy: state === 'BLOCKED' ? blockedBy : []};
});
const failures = records.filter(row => row.state === 'FAIL');
fs.writeFileSync('ci-matrix-acceptance.json', JSON.stringify({
  schema: 1, platform, architecture: process.env.RUNNER_ARCHITECTURE,
  firstFailure: failures[0]?.id ?? null, failures: failures.map(x => x.id), records,
}, null, 2) + '\n');
const summary = '## Clickless matrix acceptance (' + platform + ')\n\n' +
  '| Check | Result | Blocking prerequisite |\n| --- | --- | --- |\n' +
  records.map(x => '| ' + x.label + ' | ' + x.state + ' | ' + x.blockedBy.join(', ') + ' |').join('\n') + '\n';
if (process.env.GITHUB_STEP_SUMMARY) fs.appendFileSync(process.env.GITHUB_STEP_SUMMARY, summary);
console.log(summary);
