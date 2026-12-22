import { group, route } from '@askrjs/askr/router';
import { requireAnonymous } from '@askrjs/auth';
import LoginPage from './login';
import LogoutPage from './logout';
import { pageTitle } from '@/shared/routes';

const signIn = { title: pageTitle('Sign in') };
const signOut = { title: pageTitle('Sign out') };

export function registerGuestRoutes(): void {
  route('/', LoginPage, signIn);
  route('/login', LoginPage, signIn);
  route('/auth', LoginPage, signIn);
  route('/auth/login', LoginPage, signIn);
}

export function registerLogoutRoute(): void {
  route('/logout', LogoutPage, signOut);
  route('/auth/logout', LogoutPage, signOut);
}

export function registerAuthRoutes(): void {
  group({ auth: requireAnonymous() }, registerGuestRoutes);
  registerLogoutRoute();
}
