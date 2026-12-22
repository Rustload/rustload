-- The name the user gave a file, without its extension, and the one it was downloaded under
-- (checksum files know that one).
ALTER TABLE downloads ADD COLUMN custom_name TEXT;
ALTER TABLE downloads ADD COLUMN original_name TEXT;
-- New name of the package's folder, given once its files are done with.
ALTER TABLE packages ADD COLUMN folder_name TEXT;
-- JSON array: what was extracted, relative to the package's folder.
ALTER TABLE packages ADD COLUMN extracted TEXT;
