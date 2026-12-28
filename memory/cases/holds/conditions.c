#include <stdlib.h>
#include <stdatomic.h>
#include <pthread.h>
extern void retain(unsigned *);
extern pthread_mutex_t lock;
void publish(unsigned *p){ retain(p); }
void callback(void (*f)(unsigned *), unsigned *p){f(p);}
void synchronized_write(unsigned *x) {
    pthread_mutex_lock(&lock);
    *x = 1;
    pthread_mutex_unlock(&lock);
}
void send_to_thread(pthread_t *id, void *(*work)(void *), void *p){
    pthread_create(id, NULL, work, p);
}
unsigned count(_Atomic unsigned *n){return atomic_fetch_add(n, 1);}
void maybe_drop(unsigned *p,unsigned owned){if(owned)free(p);}
unsigned *choose(unsigned *borrowed,unsigned own){return own ? malloc(sizeof(unsigned)) : borrowed;}
unsigned *acquire(void){return calloc(1,sizeof(unsigned));}
void recursive(unsigned *p,unsigned n){if(n)recursive(p,n-1);else publish(p);}
