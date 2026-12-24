import { Block, Heading, Page } from '@askrjs/themes/components';
import SqrzlBrand from '@/pages/brand';

export default function AuthCard({
  title,
  children,
}: {
  title: string;
  children: unknown;
}) {
  return (
    <Page background="muted" center>
      <Block
        direction="column"
        width="full"
        maxWidth="sm"
        marginX="auto"
        padding={{ base: 'xl', sm: '2xl' }}
        gap="xl"
        background="raised"
        border
        radius="xl"
        shadow="md"
        data-sqrzl-slot="auth-centered"
      >
        <Block
          direction="column"
          align="center"
          gap="md"
          data-sqrzl-slot="auth-heading"
        >
          <SqrzlBrand />
          <Heading level={1} size="2xl">
            {title}
          </Heading>
        </Block>
        {children}
      </Block>
    </Page>
  );
}
