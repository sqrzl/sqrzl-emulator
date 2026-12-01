from __future__ import annotations

import os
import base64
import smtplib
import time
import urllib.error
import urllib.parse
import urllib.request
import json
from email.message import EmailMessage
from pathlib import Path
from typing import Any

import pytest


def _mailbox_subject(prefix: str) -> tuple[str, str]:
    suffix = Path("/tmp").name if Path("/tmp").exists() else "msg"
    mailbox = f"{prefix}-{suffix}-{os.urandom(4).hex()}@example.com"
    subject = f"Email emulator SDK {prefix} {mailbox}"
    return mailbox, subject


def _admin_json_request(
    server,
    path: str,
    method: str = "GET",
    body: dict[str, object] | None = None,
) -> dict[str, Any]:
    if not server.ui_url:
        pytest.skip("ui_url is not configured for SDK fixture")

    if not hasattr(_admin_json_request, "_opener"):
        opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor())
        _admin_json_request._opener = opener
    else:
        opener = _admin_json_request._opener

    ui_url = server.ui_url.rstrip("/")

    login_url = f"{ui_url}/admin/v1/auth/login"
    login_request = urllib.request.Request(
        login_url,
        method="POST",
        headers={"content-type": "application/json"},
        data=(
            f'{{"username":"{server.access_key_id}","password":"{server.secret_access_key}"}}'
        ).encode(),
    )
    try:
        opener.open(login_request)
    except urllib.error.HTTPError:
        # If login is unavailable for this fixture mode, continue and rely on unauthenticated
        # admin endpoints if the server is configured with ADMIN_AUTH_DISABLED=true.
        pass

    headers = {"accept": "application/json"}
    if body is not None:
        data = json.dumps(body).encode()
        headers["content-type"] = "application/json"
    else:
        data = None

    request = urllib.request.Request(
        f"{ui_url}{path}",
        method=method,
        headers=headers,
        data=data,
    )
    with opener.open(request) as response:
        payload = response.read()
    return json.loads(payload)


def _list_mailbox_messages(server, mailbox: str) -> list[dict[str, Any]]:
    encoded = urllib.parse.quote(mailbox, safe="")
    response = _admin_json_request(
        server,
        f"/admin/v1/mailboxes/{encoded}/messages",
        "GET",
    )
    return response.get("items", [])


def _get_mailbox_message(server, mailbox: str, message_id: str) -> dict[str, Any]:
    encoded = urllib.parse.quote(mailbox, safe="")
    encoded_message = urllib.parse.quote(message_id, safe="")
    return _admin_json_request(
        server,
        f"/admin/v1/mailboxes/{encoded}/messages/{encoded_message}",
        "GET",
    )


def _wait_for_messages(server, mailbox: str, minimum: int = 1) -> list[dict[str, Any]]:
    deadline = time.time() + 8
    while time.time() < deadline:
        messages = _list_mailbox_messages(server, mailbox)
        if len(messages) >= minimum:
            return messages
        time.sleep(0.2)
    return messages


def test_smtp_sdk_sends_message(sqrzl_server):
    sqrzl_server.require_provider("smtp")
    mailbox, subject = _mailbox_subject("smtp")

    message = EmailMessage()
    message["From"] = "sender@example.com"
    message["To"] = mailbox
    message["Subject"] = subject
    message.set_content(f"SDK SMTP body for {subject}")

    with smtplib.SMTP("127.0.0.1", sqrzl_server.smtp_port, timeout=5) as client:
        client.send_message(message)

    messages = _wait_for_messages(sqrzl_server, mailbox)
    assert messages, f"no messages found for mailbox {mailbox}"
    detail = _get_mailbox_message(sqrzl_server, mailbox, messages[0]["message_id"])
    assert detail["subject"] == subject


def test_sendgrid_sdk_send(sqrzl_server):
    sqrzl_server.require_provider("sendgrid")
    sendgrid = pytest.importorskip("sendgrid")
    from sendgrid.helpers.mail import Mail

    mailbox, subject = _mailbox_subject("sendgrid")
    api_key = sqrzl_server.sendgrid_api_key
    client = sendgrid.SendGridAPIClient(api_key)
    client.client.host = sqrzl_server.api_url

    body = Mail(
        from_email="sender@example.com",
        to_emails=mailbox,
        subject=subject,
        plain_text_content=f"SDK SendGrid body for {subject}",
        html_content=f"<p>SDK SendGrid body for {subject}</p>",
    )
    response = client.send(body)

    assert int(response.status_code) in {200, 201, 202}
    header = {name.lower(): value for name, value in response.headers.items()}
    assert header.get("x-message-id")

    messages = _wait_for_messages(sqrzl_server, mailbox)
    assert messages, f"no messages found for mailbox {mailbox}"
    detail = _get_mailbox_message(sqrzl_server, mailbox, messages[0]["message_id"])
    assert detail["subject"] == subject


def test_ses_sdk_send(sqrzl_server):
    sqrzl_server.require_provider("ses")
    boto3 = pytest.importorskip("boto3")
    botocore_config = pytest.importorskip("botocore.config")

    mailbox, subject = _mailbox_subject("ses")
    client = boto3.client(
        "sesv2",
        endpoint_url=sqrzl_server.api_url,
        aws_access_key_id=sqrzl_server.access_key_id,
        aws_secret_access_key=sqrzl_server.secret_access_key,
        region_name="us-east-1",
        config=botocore_config.Config(signature_version="s3v4"),
    )

    response = client.send_email(
        FromEmailAddress="sender@example.com",
        Destination={"ToAddresses": [mailbox]},
        Content={
            "Simple": {
                "Subject": {"Data": subject},
                "Body": {"Text": {"Data": f"SDK SES body for {subject}"}},
                "Attachments": [
                    {
                        "FileName": "sdk.txt",
                        "RawContent": b"SDK attachment",
                        "ContentType": "text/plain",
                        "ContentTransferEncoding": "BASE64",
                        "ContentDisposition": "INLINE",
                        "ContentId": "sdk-attachment",
                    }
                ],
            }
        },
    )

    assert "MessageId" in response

    messages = _wait_for_messages(sqrzl_server, mailbox)
    assert messages, f"no messages found for mailbox {mailbox}"
    detail = _get_mailbox_message(sqrzl_server, mailbox, messages[0]["message_id"])
    assert detail["subject"] == subject
    assert detail["attachments"] == [
        {"filename": "sdk.txt", "content_type": "text/plain", "size": 14}
    ]


def test_ses_sdk_tags_configuration_set_and_event_publishing(sqrzl_server):
    sqrzl_server.require_provider("ses")
    boto3 = pytest.importorskip("boto3")
    botocore_config = pytest.importorskip("botocore.config")
    botocore_exceptions = pytest.importorskip("botocore.exceptions")
    import http.server
    import threading

    received: list[tuple[dict[str, str], bytes]] = []

    class Receiver(http.server.BaseHTTPRequestHandler):
        def do_POST(self):  # noqa: N802 - http.server API
            length = int(self.headers.get("content-length", "0"))
            received.append(
                ({k.lower(): v for k, v in self.headers.items()}, self.rfile.read(length))
            )
            self.send_response(200)
            self.send_header("content-length", "0")
            self.end_headers()

        def log_message(self, *_args):
            pass

    httpd = http.server.HTTPServer(("127.0.0.1", 0), Receiver)
    threading.Thread(target=httpd.serve_forever, daemon=True).start()
    try:
        mailbox, subject = _mailbox_subject("ses-events")
        client = boto3.client(
            "sesv2",
            endpoint_url=sqrzl_server.api_url,
            aws_access_key_id=sqrzl_server.access_key_id,
            aws_secret_access_key=sqrzl_server.secret_access_key,
            region_name="us-east-1",
            config=botocore_config.Config(signature_version="s3v4"),
        )
        content = {
            "Simple": {
                "Subject": {"Data": subject},
                "Body": {"Text": {"Data": "tagged SES body"}},
            }
        }
        _admin_json_request(
            sqrzl_server,
            "/admin/v1/ses-event-destinations/sqrzl-events",
            method="PUT",
            body={
                "callback_url": f"http://127.0.0.1:{httpd.server_port}/ses",
                "event_types": ["Delivery"],
            },
        )

        response = client.send_email(
            FromEmailAddress="sender@example.com",
            Destination={"ToAddresses": [mailbox]},
            ConfigurationSetName="sqrzl-events",
            EmailTags=[
                {"Name": "tenant", "Value": "tenant-a"},
                {"Name": "order_id", "Value": "o-42.v1@shop"},
            ],
            Content=content,
        )
        message_id = response["MessageId"]

        with pytest.raises(botocore_exceptions.ClientError) as missing:
            client.send_email(
                FromEmailAddress="sender@example.com",
                Destination={"ToAddresses": [mailbox]},
                ConfigurationSetName="missing-set",
                Content=content,
            )
        assert missing.value.response["Error"]["Code"] == "NotFoundException"
        with pytest.raises(botocore_exceptions.ClientError) as invalid:
            client.send_email(
                FromEmailAddress="sender@example.com",
                Destination={"ToAddresses": [mailbox]},
                EmailTags=[{"Name": "dup", "Value": "1"}, {"Name": "dup", "Value": "2"}],
                Content=content,
            )
        assert invalid.value.response["Error"]["Code"] == "BadRequestException"

        detail = _get_mailbox_message(sqrzl_server, mailbox, message_id)
        assert detail["configuration_set_name"] == "sqrzl-events"
        assert detail["email_tags"] == [
            {"name": "tenant", "value": "tenant-a"},
            {"name": "order_id", "value": "o-42.v1@shop"},
        ]

        delivery_request = {"request_id": f"delivery-{os.urandom(8).hex()}", "message_id": message_id, "event_type": "Delivery"}
        delivered = _admin_json_request(
            sqrzl_server,
            "/admin/v1/ses-events",
            method="POST",
            body=delivery_request,
        )
        complained = _admin_json_request(
            sqrzl_server,
            "/admin/v1/ses-events",
            method="POST",
            body={"message_id": message_id, "event_type": "Complaint"},
        )
        replay = _admin_json_request(sqrzl_server, "/admin/v1/ses-events", method="POST", body=delivery_request)
        assert replay["event_id"] == delivered["event_id"]
        assert replay["state"] == "completed"
        assert "__sqrzl_request_fingerprint" not in replay
        assert delivered["callback"]["state"] == "succeeded"
        assert "callback" not in complained
        assert len(received) == 1
        headers, body = received[0]
        assert headers["x-amz-sns-message-type"] == "Notification"
        envelope = json.loads(body)
        record = json.loads(envelope["Message"])
        assert record["eventType"] == "Delivery"
        assert record["mail"]["messageId"] == message_id
        assert record["mail"]["tags"]["tenant"] == ["tenant-a"]
        assert record["mail"]["tags"]["ses:configuration-set"] == ["sqrzl-events"]
        assert record["delivery"]["recipients"] == [mailbox]

        listed = _admin_json_request(
            sqrzl_server,
            f"/admin/v1/ses-events?message_id={urllib.parse.quote(message_id)}",
        )
        assert [item["event_type"] for item in listed["items"]] == [
            "Delivery",
            "Complaint",
        ]
        assert (
            _get_mailbox_message(sqrzl_server, mailbox, message_id)["delivery_state"]
            == "delivered"
        )
    finally:
        httpd.shutdown()


def test_azure_communication_email_sdk_send(sqrzl_server):
    sqrzl_server.require_provider("acs")
    email_mod = pytest.importorskip("azure.communication.email")
    azure_transport = pytest.importorskip("azure.core.pipeline.transport")

    mailbox, subject = _mailbox_subject("acs")
    access_key = base64.b64encode(b"shared-secret").decode("ascii")
    os.environ["ACS_CONNECTION_STRING"] = (
        f"endpoint={sqrzl_server.api_url};accesskey={access_key}"
    )

    class LocalHttpTransport(azure_transport.RequestsTransport):
        def send(self, request, **kwargs):
            # The ACS connection-string constructor normalizes endpoints to
            # HTTPS. The emulator intentionally serves plain HTTP, so rewrite
            # only at the transport boundary after the official HMAC policy has
            # signed the request.
            if request.url.startswith("https://"):
                request.url = "http://" + request.url.removeprefix("https://")
            return super().send(request, **kwargs)

    client = email_mod.EmailClient.from_connection_string(
        os.environ["ACS_CONNECTION_STRING"],
        transport=LocalHttpTransport(),
    )

    attachment_size = 6_000_000
    message = {
        "senderAddress": "sender@example.com",
        "recipients": {"to": [{"address": mailbox}]},
        "content": {
            "subject": subject,
            "plainText": f"SDK ACS body for {subject}",
            "html": f"<p>SDK ACS body for {subject}</p>",
        },
        "attachments": [
            {
                "name": "statement.pdf",
                "contentType": "application/pdf",
                "contentInBase64": base64.b64encode(bytes(attachment_size)).decode("ascii"),
            }
        ],
    }

    poller = client.begin_send(message)
    poller.result(timeout=10)

    messages = _wait_for_messages(sqrzl_server, mailbox)
    assert messages, f"no messages found for mailbox {mailbox}"
    detail = _get_mailbox_message(sqrzl_server, mailbox, messages[0]["message_id"])
    assert detail["subject"] == subject
    assert detail["attachments"] == [
        {"filename": "statement.pdf", "content_type": "application/pdf", "size": attachment_size}
    ]


def test_sendgrid_sdk_rejects_projected_capture_limit(sqrzl_server):
    sqrzl_server.require_provider("sendgrid")
    sendgrid = pytest.importorskip("sendgrid")
    errors = pytest.importorskip("python_http_client.exceptions")
    from sendgrid.helpers.mail import Mail

    prefix = os.urandom(4).hex()
    recipients = [f"capture-{prefix}-{n}@example.com" for n in range(50)]
    client = sendgrid.SendGridAPIClient(sqrzl_server.sendgrid_api_key)
    client.client.host = sqrzl_server.api_url
    message = Mail(from_email="sender@example.com", to_emails=recipients,
                   subject="local capture limit", plain_text_content="x" * (1536 * 1024))
    with pytest.raises(errors.HTTPError) as error:
        client.send(message)
    assert error.value.status_code == 413
    assert b"local 64 MiB aggregate limit" in error.value.body
    assert _list_mailbox_messages(sqrzl_server, recipients[0]) == []
    accepted = client.send(Mail(from_email="sender@example.com", to_emails=recipients[0],
                                subject="retry after limit", plain_text_content="small"))
    assert accepted.status_code == 202
    assert _wait_for_messages(sqrzl_server, recipients[0])


def test_acs_email_sdk_rejects_projected_capture_limit(sqrzl_server):
    sqrzl_server.require_provider("acs")
    email_mod = pytest.importorskip("azure.communication.email")
    azure_transport = pytest.importorskip("azure.core.pipeline.transport")
    from azure.core.exceptions import HttpResponseError

    class LocalHttpTransport(azure_transport.RequestsTransport):
        def send(self, request, **kwargs):
            if request.url.startswith("https://"):
                request.url = "http://" + request.url.removeprefix("https://")
            return super().send(request, **kwargs)

    access_key = base64.b64encode(b"shared-secret").decode("ascii")
    client = email_mod.EmailClient.from_connection_string(
        f"endpoint={sqrzl_server.api_url};accesskey={access_key}", transport=LocalHttpTransport())
    prefix = os.urandom(4).hex()
    recipients = [f"capture-{prefix}-{n}@example.com" for n in range(50)]
    message = {"senderAddress": "sender@example.com", "recipients": {"to": [{"address": address} for address in recipients]},
               "content": {"subject": "local capture limit", "plainText": "x" * (1536 * 1024)}}
    with pytest.raises(HttpResponseError) as error:
        client.begin_send(message)
    assert error.value.status_code == 413
    assert error.value.error.code == "RequestBodyTooLarge"
    assert "local 64 MiB aggregate limit" in str(error.value)
    assert _list_mailbox_messages(sqrzl_server, recipients[0]) == []
    message["content"]["plainText"] = "small"
    message["recipients"]["to"] = [{"address": recipients[0]}]
    client.begin_send(message).result(timeout=10)
    assert _wait_for_messages(sqrzl_server, recipients[0])


def test_smtp_sdk_rejects_projected_capture_limit(sqrzl_server):
    sqrzl_server.require_provider("smtp")
    prefix = os.urandom(4).hex()
    recipients = [f"capture-{prefix}-{n}@example.com" for n in range(20)]
    message = EmailMessage()
    message["From"] = "sender@example.com"
    message["To"] = ", ".join(recipients)
    message["Subject"] = "local capture limit"
    message.set_content("x" * (1024 * 1024))
    with smtplib.SMTP("127.0.0.1", sqrzl_server.smtp_port, timeout=10) as client:
        with pytest.raises(smtplib.SMTPDataError) as error:
            client.send_message(message)
        assert error.value.smtp_code == 552
        assert b"local 64 MiB aggregate limit" in error.value.smtp_error
        assert _list_mailbox_messages(sqrzl_server, recipients[0]) == []
        message.replace_header("To", recipients[0])
        message.set_content("small")
        client.send_message(message)
    assert _wait_for_messages(sqrzl_server, recipients[0])
