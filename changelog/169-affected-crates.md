type: Changed
Pull requests that touch only documentation or crates nothing else depends on skip the unaffected test and drop-in jobs (they still report success), so checks come back sooner; main, releases and any change to workflows, scripts, lock file or patches run everything.
