import { mount } from 'svelte';
import './app.css';
import App from './App.svelte';
import { setLocale, getLocale } from './lib/i18n/index.svelte';

setLocale(getLocale());
mount(App, { target: document.getElementById('app') as HTMLElement });
