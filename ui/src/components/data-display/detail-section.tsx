import { Block, Toolbar } from '@askrjs/themes/components';

export default function DetailSection({
  id,
  title,
  actions,
  children,
}: {
  id: string;
  title: string;
  actions?: unknown;
  children: unknown;
}) {
  return (
    <section aria-labelledby={id} data-sqrzl-slot="detail-section">
      <Block direction="column" gap="sm">
        <Toolbar title={<span id={id}>{title}</span>} actions={actions} />
        {children}
      </Block>
    </section>
  );
}
