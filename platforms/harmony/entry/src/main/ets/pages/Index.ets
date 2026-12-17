import { webview } from '@kit.ArkWeb';
import { common } from '@kit.AbilityKit';

const VIRTUAL_ORIGIN = 'https://p0nic.local';

function guessMime(path: string): string {
  const lower = path.toLowerCase();
  if (lower.endsWith('.html')) return 'text/html';
  if (lower.endsWith('.js') || lower.endsWith('.mjs')) return 'application/javascript';
  if (lower.endsWith('.wasm')) return 'application/wasm';
  if (lower.endsWith('.svg')) return 'image/svg+xml';
  if (lower.endsWith('.png')) return 'image/png';
  if (lower.endsWith('.webmanifest') || lower.endsWith('.json')) return 'application/manifest+json';
  if (lower.endsWith('.css')) return 'text/css';
  return 'application/octet-stream';
}

/**
 * Full-screen offline ArkWeb container for P0NIC (HarmonyOS NEXT H1).
 * Serves the bundled `rawfile/www/` WebAssembly core over a virtual HTTPS origin
 * (`https://p0nic.local/`) so ES modules, `WebAssembly.instantiate`, WebAudio,
 * and `localStorage` save persistence work 100% offline with zero network access.
 */
@Entry
@Component
struct Index {
  private controller: webview.WebviewController = new webview.WebviewController();

  build() {
    Column() {
      Web({ src: `${VIRTUAL_ORIGIN}/index.html`, controller: this.controller })
        .width('100%')
        .height('100%')
        .backgroundColor('#0E0B1B')
        .javaScriptAccess(true)
        .domStorageAccess(true)
        .fileAccess(true)
        .databaseAccess(true)
        .mediaPlayGestureAccess(false)
        .zoomAccess(false)
        .overviewModeAccess(false)
        .overScrollMode(OverScrollMode.NEVER)
        .expandSafeArea([SafeAreaType.SYSTEM, SafeAreaType.CUTOUT], [SafeAreaEdge.TOP, SafeAreaEdge.BOTTOM, SafeAreaEdge.START, SafeAreaEdge.END])
        .onInterceptRequest((event) => {
          if (!event) {
            return null;
          }
          const url = event.request.getRequestUrl();
          if (!url.startsWith(VIRTUAL_ORIGIN)) {
            return null;
          }
          const clean = url.slice(VIRTUAL_ORIGIN.length).split('?')[0].split('#')[0];
          const rel = (clean === '' || clean === '/') ? 'index.html' : clean.replace(/^\/+/, '');
          const ctx = getContext(this) as common.UIAbilityContext;
          try {
            const bytes = ctx.resourceManager.getRawFileContentSync(`www/${rel}`);
            const resp = new WebResourceResponse();
            resp.setResponseData(bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength));
            resp.setResponseEncoding('utf-8');
            resp.setResponseMimeType(guessMime(rel));
            resp.setResponseCode(200);
            resp.setReasonMessage('OK');
            resp.setResponseHeader([
              { headerKey: 'Access-Control-Allow-Origin', headerValue: '*' },
              { headerKey: 'Cache-Control', headerValue: 'no-cache' },
            ]);
            return resp;
          } catch (_e) {
            return null;
          }
        })
    }
    .width('100%')
    .height('100%')
    .backgroundColor('#0E0B1B')
  }
}
