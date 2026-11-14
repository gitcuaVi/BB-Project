<?php

use Illuminate\Support\Facades\Schedule;

// Privacy retention cho session summary (12.05).
Schedule::command('core:prune-session-summaries')->daily()->withoutOverlapping();
