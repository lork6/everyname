-- everyname: names next to an existing table. Nothing in the existing table changes.
DO $everyname$
BEGIN
  IF current_setting('server_encoding') <> 'UTF8' THEN
    RAISE EXCEPTION 'everyname needs a database with UTF8 encoding, this one uses %', current_setting('server_encoding');
  END IF;
END
$everyname$;

CREATE TABLE {names} (
  id           bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  person_id    {key_type} NOT NULL REFERENCES {people} ({people_key}) ON DELETE CASCADE,
  full_name    text NOT NULL,            -- exactly as the person entered it
  locale       text,
  name_order   text CHECK (name_order IN ('givenFirst', 'surnameFirst')),
  name_use     text NOT NULL DEFAULT 'usual'
               CHECK (name_use IN ('official', 'usual', 'nickname', 'old', 'temporary')),
  parts        jsonb,
  call_me      text,
  reading      text,
  sort_as      text,                     -- sort form set by hand
  variant_of   bigint REFERENCES {names} (id) ON DELETE SET NULL,
  valid_from   date,
  valid_to     date,
  origin       text NOT NULL DEFAULT 'person' CHECK (origin IN ('person', 'migrated')),
  needs_review boolean NOT NULL DEFAULT false,
  sort_text    text,                     -- computed by the core
  key_version  integer                   -- empty: the keys must be recomputed
);
CREATE INDEX {names_person} ON {names} (person_id);
CREATE INDEX {names_variant} ON {names} (variant_of) WHERE variant_of IS NOT NULL;
CREATE INDEX {names_version} ON {names} (key_version, id);
-- Finds names that have no keys yet. A hash index has no length limit, unlike a B-tree.
CREATE INDEX {names_unkeyed} ON {names} USING hash (full_name) WHERE key_version IS NULL;

CREATE TABLE {keys} (
  name_id bigint NOT NULL REFERENCES {names} (id) ON DELETE CASCADE,
  pos     integer NOT NULL,
  kind    text NOT NULL,
  key     text COLLATE "C" NOT NULL,     -- the first {key_length} characters
  rest    text NOT NULL,                 -- the remainder, because a B-tree entry has a size limit
  PRIMARY KEY (name_id, pos)
);
CREATE INDEX {keys_search} ON {keys} (key, kind, name_id);

-- The layer writes key_version as a negative number, and this trigger makes it positive.
-- Any other program that writes a name leaves it empty, so stale keys are never trusted.
CREATE FUNCTION {track}() RETURNS trigger LANGUAGE plpgsql SET search_path = pg_catalog AS $everyname$
BEGIN
  IF NEW.key_version < 0 THEN
    NEW.key_version := -NEW.key_version;
  ELSIF TG_OP = 'INSERT'
     OR NEW.key_version IS DISTINCT FROM OLD.key_version
     OR NEW.sort_text IS DISTINCT FROM OLD.sort_text
     OR (NEW.full_name, NEW.locale, NEW.parts, NEW.reading, NEW.sort_as)
        IS DISTINCT FROM (OLD.full_name, OLD.locale, OLD.parts, OLD.reading, OLD.sort_as) THEN
    NEW.key_version := NULL;
    NEW.sort_text := NULL;
  END IF;
  RETURN NEW;
END
$everyname$;
CREATE TRIGGER {track_trigger} BEFORE INSERT OR UPDATE ON {names}
  FOR EACH ROW EXECUTE FUNCTION {track}();

-- A function, because each statement in it sees what a concurrent change has just committed.
CREATE FUNCTION {set_keys}(id bigint, kinds text[], keys text[], rests text[]) RETURNS bigint
  LANGUAGE plpgsql SET search_path = pg_catalog AS $everyname$
BEGIN
  DELETE FROM {keys} k WHERE k.name_id = $1;
  INSERT INTO {keys} (name_id, pos, kind, key, rest)
    SELECT $1, u.pos, u.kind, u.key, u.rest
    FROM unnest($2, $3, $4) WITH ORDINALITY AS u (kind, key, rest, pos);
  RETURN $1;
END
$everyname$;
