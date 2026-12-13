int hsy_conn_getc(uint8_t* conn);
size_t hsy_conn_read(uint8_t* out, size_t count, uint8_t* conn);
int hsy_conn_failed(uint8_t* conn);
const uint8_t* hsy_conn_error(void);
void hsy_conn_close(uint8_t* conn);
int hsy_conn_getc(uint8_t* conn) { (void)conn; return -1; }
size_t hsy_conn_read(uint8_t* out, size_t count, uint8_t* conn) { (void)out; (void)count; (void)conn; return 0; }
int hsy_conn_failed(uint8_t* conn) { (void)conn; return 1; }
int hsy_conn_write(uint8_t* conn, const uint8_t* data, size_t n) { (void)conn; (void)data; (void)n; return -1; }
const uint8_t* hsy_conn_error(void) { return (const uint8_t*)""; }
void hsy_conn_close(uint8_t* conn) { (void)conn; }
void hsy_conn_shutdown(uint8_t* conn) { (void)conn; }

