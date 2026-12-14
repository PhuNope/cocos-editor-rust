// CI only. Measure a first launch without HTTP, CDP, project data or
// credentials. The runtime probes always create their own fresh profiles.
import { execFile } from 'node:child_process';
import { mkdtemp, rm, stat } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { isAbsolute, join } from 'node:path';
import { promisify } from 'node:util';

const chrome = process.env.COCOS_TEST_CHROME;
if (!chrome || !isAbsolute(chrome) || !(await stat(chrome)).isFile()) {
    throw new Error('Absolute Chromium executable required');
}

const root = await mkdtemp(join(tmpdir(), 'cocos-chrome-'));
const html = '<body><script>document.body.textContent="COCOS_HEADLESS_READY"</script>';
const args = [
    '--headless', '--no-first-run', '--no-default-browser-check',
    '--disable-background-networking', '--disable-dev-shm-usage',
    '--user-data-dir=' + join(root, 'profile'), '--dump-dom',
    ...(process.env.COCOS_CHROMIUM_NO_SANDBOX === '1' ? ['--no-sandbox'] : []),
    'data:text/html,' + encodeURIComponent(html),
];
const start = performance.now();
try {
    const { stdout } = await promisify(execFile)(chrome, args, {
        timeout: 25000, killSignal: 'SIGKILL', maxBuffer: 1024 * 1024, windowsHide: true,
    });
    // A literal marker in a script or an unexecuted document cannot pass.
    if (!stdout.includes('<body>COCOS_HEADLESS_READY</body>')) {
        throw new Error('Chromium first launch did not execute the DOM probe');
    }
} finally {
    console.log('Chromium first launch and DOM check took %d ms', Math.round(performance.now() - start));
    await rm(root, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 });
}
