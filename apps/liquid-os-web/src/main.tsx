import React from 'react';
import ReactDOM from 'react-dom/client';
import './styles/tokens.css';
import './styles/base.css';
import './styles/shell.css';
import './styles/master-deck.css';
import './styles/ephemeral-stack.css';
import './styles/omni-bar.css';
import './styles/overlays.css';
import './styles/v6-intent-canvas.css';
import './styles/v7-living-surfaces.css';
import { App } from './App';

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>
);
