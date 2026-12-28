#include <stdio.h>
unsigned *acquire(unsigned *,unsigned);
void finish(unsigned *,unsigned);
static unsigned *saved;
static void retain(unsigned *p){ saved=p; }
static void visit(void (*hook)(unsigned *),unsigned *p){hook(p);}
int main(void){
    unsigned owner,local=17;
    if(scanf("%u",&owner)!=1)return 1;
    unsigned *selected=acquire(&local,owner);
    if(!selected)return 2;
    visit(retain,selected);
    *saved=42;
    saved=NULL;
    finish(selected,owner);
    printf("%u\n",local);
    return 0;
}
