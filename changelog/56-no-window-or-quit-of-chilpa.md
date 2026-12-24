type: Changed
chiltuipa no longer asks Chilpa to show its window or to quit: both can run at the same time on
Chilpa's own data folder, with settings of its own for tabs, keys and scans. An older Chilpa library is
not upgraded unless `--upgrade-library` is given (it asks; Chilpa's own upgrade keeps a backup). A lock
on the profile folder (a file lock, no session bus needed) replaces the check for a running Chilpa ([#56](https://github.com/aclater/chiltuipa/issues/56)).
