import { state } from '@askrjs/askr';
import { currentRoute, navigate } from '@askrjs/askr/router';
import {
  Block,
  Button,
  Field,
  FieldError,
  Input,
  Label,
  Text,
} from '@askrjs/themes/components';
import { isDevAuthBypassed, loginAdminSession } from '@/features/auth';
import { adminBucketsPath } from '@/shared/routes';
import AuthCard from './auth-card';

function resolveNextTarget() {
  const next = currentRoute().query.get('next');
  return next && next.startsWith('/') && !next.startsWith('//')
    ? next
    : adminBucketsPath();
}

export default function LoginPage() {
  const [error, setError] = state('');
  const [isSigningIn, setIsSigningIn] = state(false);
  const nextTarget = resolveNextTarget();

  async function handleSubmit(event: Event) {
    event.preventDefault();
    if (isSigningIn() || !(event.target instanceof HTMLFormElement)) return;

    const form = new FormData(event.target);
    setError('');
    setIsSigningIn(true);
    try {
      await loginAdminSession({
        username: String(form.get('username') ?? '').trim(),
        password: String(form.get('password') ?? ''),
      });
      navigate(nextTarget, { history: 'replace' });
    } catch (caughtError) {
      setError(
        caughtError instanceof Error
          ? caughtError.message
          : 'The admin server is unavailable right now.'
      );
    } finally {
      setIsSigningIn(false);
    }
  }

  if (isDevAuthBypassed()) {
    return (
      <AuthCard title="Local development mode">
        <Block direction="column" gap="md">
          <Text>Admin sign-in is bypassed in local development.</Text>
          <Button onPress={() => navigate(nextTarget)}>Open admin</Button>
        </Block>
      </AuthCard>
    );
  }

  return (
    <AuthCard title="Sign in">
      <form onSubmit={handleSubmit}>
        <Block direction="column" gap="md">
          <Field>
            <Label for="username">Username</Label>
            <Input
              id="username"
              name="username"
              autoComplete="username"
              spellCheck={false}
              required
              disabled={isSigningIn()}
            />
          </Field>
          <Field>
            <Label for="password">Password</Label>
            <Input
              id="password"
              name="password"
              type="password"
              autoComplete="current-password"
              required
              disabled={isSigningIn()}
            />
          </Field>
          <Block direction="column" gap="xs">
            <div data-sqrzl-slot="auth-error">
              {error() ? <FieldError role="alert">{error()}</FieldError> : null}
            </div>
            <Button
              type="submit"
              variant="primary"
              size="lg"
              width="full"
              disabled={isSigningIn()}
              aria-busy={isSigningIn()}
            >
              {isSigningIn() ? 'Signing in…' : 'Sign in'}
            </Button>
          </Block>
        </Block>
      </form>
    </AuthCard>
  );
}
