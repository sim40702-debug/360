import { createRoot } from 'react-dom/client';
import App from './App';
import './styles.css';

// disabilita il menu contestuale del browser (app desktop), tranne nei campi di testo
window.addEventListener('contextmenu', (e) => {
  const t = e.target as HTMLElement;
  if (!(t instanceof HTMLInputElement || t instanceof HTMLTextAreaElement)) e.preventDefault();
});

createRoot(document.getElementById('root')!).render(<App />);
