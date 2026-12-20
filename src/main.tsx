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
import { getApi } from './api';
import { AppProvider } from './app/store';
import { App } from './app/App';

// Block the browser's default context menu and file-drop navigation inside the app.
window.addEventListener('dragover', (e) => e.preventDefault());
window.addEventListener('drop', (e) => e.preventDefault());

getApi().then((api) => {
  createRoot(document.getElementById('root')!).render(
    <AppProvider api={api}>
      <App />
    </AppProvider>,
  );
});
