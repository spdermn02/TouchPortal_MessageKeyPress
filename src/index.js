const TPClient = new (require('touchportal-api').Client)();
const { spawn } = require('child_process');
const { buildJob } = require('./actions');
const { createTyper } = require('./typer');

const pluginId = 'TouchPortal_MessageKeyPress';

let settings = {};

function logIt() {
    var curTime = new Date().toISOString();
    var message = [...arguments];
    var type = message.shift();
    console.log(curTime,":",pluginId,":"+type+":",message.join(" "));
}

const typer = createTyper({
    spawnFn: spawn,
    binPath: 'MessageKeyPress.exe',
    onTypingChange: (typing) => TPClient.stateUpdate('message_keypress_typing', String(typing)),
    log: logIt,
});

TPClient.on("Action", (message,hold) => {
    logIt('DEBUG', 'ACTION', message.actionId);
    if( message.actionId === 'message_keypress_stop' ) {
        typer.stopAll();
        return;
    }
    const job = buildJob(message.actionId, message.data);
    if( job === null ) {
        logIt('WARN',`Unknown action of ${message.actionId}`);
        return;
    }
    typer.enqueue(job);
});

TPClient.on("Settings",(data) => {
    logIt('DEBUG',JSON.stringify(data));
    if( data ) {
        data.forEach( (setting) => {
          let key = Object.keys(setting)[0];
          if( settings[key] === setting[key] ) return;
          settings[key] = setting[key];
        });
    }
});

TPClient.on("Info", (data) => {
    //TP Is connected now
    logIt('DEBUG','We are connected, received Info message');
});

TPClient.on("Close", () => {
    logIt('INFO','Touch Portal closing plugin, stopping any typing');
    typer.stopAll();
});

TPClient.connect({ pluginId });
