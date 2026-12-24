import { Brand, BrandLabel, BrandMark } from '@askrjs/themes/components';
import { Link } from '@askrjs/askr/router';
import sqrzlLogo from '@/assets/sqrzl-logo.png';
import { adminBucketsPath } from '@/shared/routes';

export default function SqrzlBrand({ home = false }: { home?: boolean }) {
  const content = (
    <>
      <BrandMark aria-hidden="true">
        <img data-sqrzl-slot="application-brand-logo" src={sqrzlLogo} alt="" />
      </BrandMark>
      <BrandLabel data-sqrzl-slot="application-brand-label">Sqrzl</BrandLabel>
    </>
  );

  return home ? (
    <Brand asChild>
      <Link href={adminBucketsPath()} aria-label="Sqrzl">
        {content}
      </Link>
    </Brand>
  ) : (
    <Brand>{content}</Brand>
  );
}
