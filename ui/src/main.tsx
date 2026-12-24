import { createSPA } from '@askrjs/askr/boot';
import { routeRegistry } from './pages/_routes';

import './styles.css';

await createSPA({
  root: document.querySelector('#app')!,
  registry: routeRegistry,
});
