CREATE TABLE pure_results (
 operation_id BLOB PRIMARY KEY NOT NULL REFERENCES operations(id),
 request_payload BLOB NOT NULL CHECK(length(request_payload) BETWEEN 1 AND 262144),
 result_payload BLOB NOT NULL CHECK(length(result_payload) BETWEEN 1 AND 65536),
 result_fingerprint BLOB NOT NULL CHECK(length(result_fingerprint)=32),
 created_at INTEGER NOT NULL
) STRICT;
CREATE TRIGGER pure_result_immutable BEFORE UPDATE ON pure_results BEGIN SELECT RAISE(ABORT,'immutable pure result'); END;
