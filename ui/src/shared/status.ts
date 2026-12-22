export type StatusTone = 'secondary' | 'success' | 'warning' | 'danger';

/** Maps a delivery or callback state to the badge tone used across the UI. */
export function statusTone(state: string): StatusTone {
  switch (state) {
    case 'delivered':
    case 'succeeded':
      return 'success';
    case 'bounced':
    case 'failed':
    case 'rejected':
      return 'danger';
    case 'pending':
      return 'warning';
    default:
      return 'secondary';
  }
}
