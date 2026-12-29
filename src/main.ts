import { mount } from 'svelte';
import '@fontsource/alegreya-sans/400.css';
import '@fontsource/alegreya-sans/400-italic.css';
import '@fontsource/alegreya-sans/500.css';
import '@fontsource/alegreya-sans/700.css';
import '@fontsource/klee-one/600.css';
import './app.css';
import App from './App.svelte';

export default mount(App, { target: document.getElementById('app')! });
