CREATE EXTENSION IF NOT EXISTS "uuid-ossp";

CREATE SCHEMA IF NOT EXISTS chronoa;

CREATE TABLE IF NOT EXISTS chronoa.main (
    id UUID PRIMARY KEY DEFAULT uuidv7(),
    org_id UUID NOT NULL, 
    site_id UUID,
    record_id UUID NOT NULL, 
    record_type TEXT NOT NULL,
    sequence_number BIGINT NOT NULL,
    event_type TEXT NOT NULL,             -- e.g. "ItemCreated" (promoted out of payload)
    event_version INTEGER NOT NULL DEFAULT 1,
    occured_at TIMESTAMPTZ NOT NULL,
    payload JSONB NOT NULL,
    metadata JSONB DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT record_sequence_positive CHECK (sequence_number > 0),
    CONSTRAINT record_stream_unique
        UNIQUE (org_id, site_id, record_type, record_id, sequence_number),
    CONSTRAINT record_type_format CHECK (record_type ~ '^[^|]+\|[^|]+$'),
    CONSTRAINT event_type_not_empty CHECK (event_type != '')
);
-- This is the most common query (used by CommandDispatcher)
CREATE INDEX IF NOT EXISTS idx_record_stream
    ON chronoa.main (org_id, site_id, record_type, record_id, sequence_number);
CREATE INDEX IF NOT EXISTS idx_org_time
    ON chronoa.main (org_id, created_at);
-- CREATE INDEX IF NOT EXISTS idx_records_organisation
--     ON chronoa.main (org_id, org_site);
-- CREATE INDEX IF NOT EXISTS idx_records_metadata 
--     ON chronoa.main USING GIN (metadata);

CREATE OR REPLACE FUNCTION prevent_event_modification()
RETURNS TRIGGER AS $$
BEGIN
    IF TG_OP = 'UPDATE' THEN
        RAISE EXCEPTION 'records are append-only. Updates are not allowed.'
            USING ERRCODE = 'P0001';
    END IF;
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'records are append-only. Deletes are not allowed.'
            USING ERRCODE = 'P0002';
    END IF;
    RETURN NULL;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER records_append_only
    BEFORE UPDATE OR DELETE ON chronoa.main
    FOR EACH ROW
    EXECUTE FUNCTION prevent_event_modification();


-- CREATE TABLE chronoa.domain_rules (
--     org_id UUID NOT NULL,
--     rule_id TEXT NOT NULL,           -- e.g. "mrp.moq_requires_stocked"
--     enabled BOOLEAN NOT NULL DEFAULT true,
--     updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
--     PRIMARY KEY (org_id, rule_id)
-- );
