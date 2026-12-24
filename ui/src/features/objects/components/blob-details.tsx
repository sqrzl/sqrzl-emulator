import { state } from '@askrjs/askr';
import { DownloadIcon } from '@askrjs/lucide';
import { Block, Button, FieldError, Text } from '@askrjs/themes/components';
import { downloadObjectContent } from '../objects.query';
import type { ObjectMetadata } from '@/adapters/api.g';
import { formatByteCount, formatRelativeTime } from '@/shared/format';
import { saveDownload } from '@/shared/download';
import DetailSection from '@/components/data-display/detail-section';
import SummaryTable from '@/components/data-display/summary-table';
import Timestamp from '@/components/data-display/timestamp';

export default function BlobDetails({
  bucketName,
  blob,
}: {
  bucketName: string;
  blob: ObjectMetadata;
}) {
  const [pending, setPending] = state(false);
  const [error, setError] = state('');
  const metadata = Object.entries(blob.metadata);

  async function download() {
    if (pending()) return;
    setPending(true);
    setError('');
    try {
      const file = await downloadObjectContent({
        bucketName,
        objectKey: blob.key,
      });
      saveDownload(file.blob, file.fileName);
    } catch (caught) {
      setError(
        caught instanceof Error
          ? caught.message
          : 'Blob download could not start.'
      );
    } finally {
      setPending(false);
    }
  }

  return (
    <Block direction="column" gap="lg">
      <DetailSection
        id="blob-details-title"
        title="Details"
        actions={
          <Button onPress={() => void download()} disabled={pending()}>
            <DownloadIcon aria-hidden="true" />
            {pending() ? 'Downloading…' : 'Download blob'}
          </Button>
        }
      >
        {error() ? <FieldError role="alert">{error()}</FieldError> : null}
        <SummaryTable
          rows={[
            ['Size', formatByteCount(blob.size)],
            ['Content type', blob.content_type ?? 'application/octet-stream'],
            [
              'Last modified',
              <Timestamp
                value={blob.last_modified}
                relative={formatRelativeTime(blob.last_modified)}
                detailed
              />,
            ],
            ['Bucket', bucketName],
            ['Key', blob.key],
            ['Storage class', blob.storage_class],
            ['Version ID', blob.version_id ?? 'Unversioned'],
            ['ETag', blob.etag],
          ]}
        />
      </DetailSection>
      <DetailSection id="blob-metadata-title" title="Custom metadata">
        {metadata.length > 0 ? (
          <SummaryTable rows={metadata} />
        ) : (
          <Text tone="muted">No custom metadata.</Text>
        )}
      </DetailSection>
    </Block>
  );
}
