import { createRoot } from 'react-dom/client';
import '@fontsource/inter/400.css';
import '@fontsource/inter/500.css';
import '@fontsource/inter/600.css';
import '@fontsource/inter/700.css';
import '@fontsource/press-start-2p/400.css';
import '@fontsource/jetbrains-mono/400.css';
import '@fontsource/jetbrains-mono/500.css';
import './styles/tokens.css';
import './styles/base.css';
import './styles/components.css';
import './styles/shell.css';
import './styles/screens.css';
import './styles/console.css';
import './styles/overlay.css';
import { getApi, type Api } from './api';
import { AppProvider } from './app/store';
import { App } from './app/App';
import { Overlay } from './features/overlay/Overlay';
import { blockContextMenu } from './lib/contextMenu';
import { installPointerWatch } from './lib/pointer';
import { trackFocus } from './lib/virtualFocus';

window.addEventListener('dragover', (e) => e.preventDefault());
window.addEventListener('drop', (e) => e.preventDefault());
blockContextMenu();
installPointerWatch();

const params = new URLSearchParams(window.location.search);
const isUninstall = '__CHECKPOINT_UNINSTALL__' in window || params.has('uninstall');
const isOverlay = '__CHECKPOINT_OVERLAY__' in window || params.has('overlay');

const root = createRoot(document.getElementById('root')!);

if (isUninstall) {
  void import('../installer/ui/Uninstall').then(({ Uninstall }) => root.render(<Uninstall />));
} else {
  void getApi().then(start);
}

function start(api: Api) {
  if (isOverlay) {
    document.documentElement.dataset.surface = 'overlay';
    trackFocus();
    root.render(<Overlay api={api} />);
    return;
  }
  root.render(
    <AppProvider api={api}>
      <App />
    </AppProvider>,
  );
}
