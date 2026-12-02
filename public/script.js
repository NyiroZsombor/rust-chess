function api(path, opt) {
    return fetch(`${API}${path}`, opt);
}

async function send_move({start, end}) {
    let res = await api("/games/{game_id}/move", {
        method: "POST",
        headers: {
            "Content-Type": "text/plain",
            "Content-Length": "4",
        },
        // NOTE: hardcoded for board sizes at most 9x9
        body: `${start}${end}`
    });

    if (!res.ok) {
        throw new Error("move rejected");
    }

    let board = res.json();
    update_board(board);
}

async function recv_move() {
    try {
        let res = await api("/games/{game_id}/board");
        let board = res.json();
        update_board(board);
    } catch (err) {
        console.error(err);
    }
}

async function create_game() {
    let res = await api("/game");

    if (!res.ok) {
        throw new Error("could not find game");
    }

    return parse_game();
}

// TODO: auth user
const API = "/api"

// TODO: favicon.ico, querry parsing, queery or url for game creation?
