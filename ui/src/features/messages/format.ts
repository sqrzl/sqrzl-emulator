import type { MailAddress } from '@/adapters/api.g';

export function formatAddressList(addresses: MailAddress[]): string {
  return (
    addresses
      .map(({ email, name }) => (name ? `${name} <${email}>` : email))
      .join(', ') || 'None'
  );
}
