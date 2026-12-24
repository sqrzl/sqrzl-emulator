import { state } from '@askrjs/askr';
import { task } from '@askrjs/askr/resources';
import { Link, navigate } from '@askrjs/askr/router';
import {
  Block,
  Button,
  FieldError,
  Spinner,
  Text,
} from '@askrjs/themes/components';
import { isDevAuthBypassed, logoutAdminSession } from '@/features/auth';
import { adminBucketsPath, loginPath } from '@/shared/routes';
import { isUnauthorized } from '@/adapters/response';
import AuthCard from './auth-card';

export default function LogoutPage() {
  if (isDevAuthBypassed()) {
    return (
      <AuthCard title="Local development mode">
        <Block direction="column" gap="md">
          <Text>Sign out is disabled while admin auth bypass is active.</Text>
          <Button asChild>
            <Link href={adminBucketsPath()}>Return to buckets</Link>
          </Button>
        </Block>
      </AuthCard>
    );
  }
  return <SignOut />;
}

function SignOut() {
  const [error, setError] = state('');

  async function signOutAndRedirect() {
    setError('');
    try {
      await logoutAdminSession();
    } catch (caughtError) {
      if (!isUnauthorized(caughtError)) {
        setError(
          caughtError instanceof Error
            ? caughtError.message
            : 'The auth server is unavailable right now.'
        );
        return;
      }
    }
    navigate(loginPath(), { history: 'replace' });
  }

  task(() => signOutAndRedirect());

  return (
    <AuthCard title={error() ? 'Sign out failed' : 'Signing out'}>
      {error() ? (
        <Block direction="column" gap="md">
          <FieldError role="alert">{error()}</FieldError>
          <Button onPress={() => void signOutAndRedirect()}>Retry</Button>
        </Block>
      ) : (
        <Block
          direction="row"
          align="center"
          justify="center"
          gap="sm"
          role="status"
        >
          <Spinner label="Signing out" />
          <Text tone="muted">Ending your session…</Text>
        </Block>
      )}
    </AuthCard>
  );
}
