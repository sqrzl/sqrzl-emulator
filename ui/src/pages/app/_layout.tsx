import { currentRoute } from '@askrjs/askr/router';
import { LogOutIcon, MoonIcon, SunIcon } from '@askrjs/lucide';
import {
  Block,
  Container,
  Header,
  NavBrand,
  NavGroup,
  NavLink,
  Navbar,
} from '@askrjs/themes/components';
import { ThemeToggle } from '@askrjs/themes/theme';
import SqrzlBrand from '@/pages/brand';
import { isDevAuthBypassed } from '@/features/auth';
import {
  adminBucketsPath,
  adminMailboxesPath,
  adminSectionOf,
  adminTextsPath,
  logoutPath,
} from '@/shared/routes';

export default function AppLayout({ children }: { children?: unknown }) {
  const showLogout = !isDevAuthBypassed();
  const section = adminSectionOf(currentRoute().path);

  return (
    <>
      <Header sticky>
        <Container paddingY="sm">
          <Navbar
            breakpoint="md"
            width="full"
            aria-label="Application navigation"
            data-sqrzl-slot="application-navbar"
          >
            <NavBrand>
              <SqrzlBrand home />
            </NavBrand>
            <NavGroup>
              <NavLink href={adminBucketsPath()} active={section === 'buckets'}>
                Buckets
              </NavLink>
              <NavLink
                href={adminMailboxesPath()}
                active={section === 'mailboxes'}
              >
                Mailboxes
              </NavLink>
              <NavLink href={adminTextsPath()} active={section === 'texts'}>
                Texts
              </NavLink>
            </NavGroup>
            <NavGroup align="end">
              <Block direction="row" align="center" gap="xs">
                <ThemeToggle
                  aria-label="Toggle theme"
                  variant="ghost"
                  size="icon"
                  darkIcon={<MoonIcon size={16} aria-hidden="true" />}
                  lightIcon={<SunIcon size={16} aria-hidden="true" />}
                />

                {showLogout ? (
                  <NavLink
                    href={logoutPath()}
                    match="exact"
                    aria-label="Log out"
                    title="Log out"
                  >
                    <LogOutIcon size={16} aria-hidden="true" />
                  </NavLink>
                ) : null}
              </Block>
            </NavGroup>
          </Navbar>
        </Container>
      </Header>
      <div data-sqrzl-slot="application-main">{children}</div>
    </>
  );
}
