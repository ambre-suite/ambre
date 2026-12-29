-- A deleted channel waits in the trash as a document does (`SRV-453`), marked
-- on its `meta` document. Its catalogue entry now carries the delete inside the
-- sealed space document, so no client asks the relay for a signed removal.
-- Every client before this one drops nothing without that signature, so an
-- entry whose removal goes here stays until an admin of the space removes it.
DROP TABLE catalogue_removals;
