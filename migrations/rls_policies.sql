ALTER TABLE chronoa.main ENABLE ROW LEVEL SECURITY;

CREATE OR REPLACE FUNCTION current_org_id() RETURNS UUID AS $$
    SELECT NULLIF(current_setting('app.current_org_id', TRUE), '')::UUID;
$$ LANGUAGE sql STABLE;

COMMENT ON FUNCTION current_org_id IS 'Returns the current org ID from session variable. Application code must set app.current_org_id before queries.';

CREATE POLICY records_org_isolation ON chronoa.main 
    FOR ALL
    USING (org_id = current_org_id())
    WITH CHECK (org_id = current_org_id());

COMMENT ON POLICY records_org_isolation ON chronoa.main IS 'Enforces org isolation: users can only access records for their org context.';

-- ALTER TABLE snapshots ENABLE ROW LEVEL SECURITY;
-- CREATE POLICY snapshots_org_isolation ON snapshots
--     FOR ALL
--     USING (org_id = current_org_id())
--     WITH CHECK (org_id = current_org_id());
-- 
-- COMMENT ON POLICY snapshots_org_isolation ON snapshots IS 'Enforces org isolation: users can only access snapshots for their org context.';


