type: Fixed
Playing a track row, or queueing with the queue key, from a music server first checks that the
server accepts a connection (1.5 s limit, off the key loop). A server that does not is named by
the label you gave it, with "check it and try again". Source and search-hit rows are not checked.
Chilpa still marks a server that came back as available only at its once-a-minute check, so the
first Enter right after an outage can still be skipped; #10 stays open.
