// Generated external player integration; not the Editor preview runtime.
import createModule from './physics/cocos-box2d-wasm-host.mjs';
const physics = /*__PHYSICS_SETTINGS__*/null;

// Call before game.init. The external player owns the compiled Engine,
// HTTPS hosting (or explicit loopback development policy), and game config.
export function preparePhysicsPlayer(cc, gameConfig, { allowLoopbackHttp = false } = {}) {
    if (typeof cc.installBox2DWasmStartup !== 'function') {
        throw new Error('Compiled Engine lacks the Physics2D WASM startup feature');
    }
    const config = {
        ...gameConfig,
        overrideSettings: {
            ...gameConfig.overrideSettings,
            physics: {
                ...gameConfig.overrideSettings?.physics,
                ...physics,
                box2DWasm: {
                    ...physics.box2DWasm,
                    baseUrl: new URL(physics.box2DWasm.baseUrl, import.meta.url).href,
                },
            },
        },
    };
    cc.installBox2DWasmStartup({
        factory: createModule, fetch: globalThis.fetch.bind(globalThis),
        crypto: globalThis.crypto.subtle, allowLoopbackHttp,
    });
    return config;
}
