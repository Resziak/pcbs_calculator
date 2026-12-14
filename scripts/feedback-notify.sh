#!/bin/sh
# Sends each new line of the feedback file to an ntfy topic as a push notification.
# NTFY_URL holds the topic and is as private as a password: keep it in .env.
: "${NTFY_URL:?set NTFY_URL in .env}"
tail -n0 -F "${FEEDBACK_FILE:-/feedback/feedback.jsonl}" | while IFS= read -r line; do
    # A failed push is only logged; the report stays in the file.
    curl -fsS -m 20 -o /dev/null -H "Title: PCBS2 feedback" ${NTFY_TOKEN:+-H "Authorization: Bearer $NTFY_TOKEN"} \
        --data-binary "$line" "$NTFY_URL" || echo "Could not notify" >&2
done
